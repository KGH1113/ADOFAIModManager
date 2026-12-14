//! A read-only subset of LevelDB's log_format.md and table_format.md.
//! Never opens a database. A corrupt or incomplete copy aborts the import.
use integer_encoding::VarInt;
use std::borrow::Cow;

type Visit<'a> = dyn FnMut(u64, &[u8], Option<&[u8]>) + 'a;

fn take<'a>(input: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    input.split_off(..count)
}

fn fixed<const N: usize>(input: &mut &[u8]) -> Option<[u8; N]> {
    take(input, N)?.try_into().ok()
}

fn number(input: &mut &[u8]) -> Option<usize> {
    let (value, len) = u64::decode_var(input)?;
    take(input, len)?;
    usize::try_from(value).ok()
}

fn u32_le(input: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(fixed(input)?))
}

fn verified(bytes: &[u8], checksum: u32) -> Option<()> {
    let masked = crc32c::crc32c(bytes)
        .rotate_right(15)
        .wrapping_add(0xa282ead8);
    (masked == checksum).then_some(())
}

pub(super) fn log(bytes: &[u8], visit: &mut Visit<'_>) -> Option<()> {
    let mut fragments = None::<Vec<u8>>;
    for mut block in bytes.chunks(32768) {
        while block.len() >= 7 {
            let checksum = u32_le(&mut block)?;
            let len = u16::from_le_bytes(fixed(&mut block)?);
            let record = take(&mut block, usize::from(len) + 1)?;
            // Writers can preallocate whole blocks with zero-filled space.
            if checksum == 0 && record == [0] && block.iter().all(|&byte| byte == 0) {
                break;
            }
            verified(record, checksum)?;
            let (&kind, data) = record.split_first()?;
            match kind {
                1 if fragments.is_none() => batch(data, visit)?,
                2 if fragments.is_none() => fragments = Some(data.to_vec()),
                3 => fragments.as_mut()?.extend_from_slice(data),
                4 => {
                    let mut full = fragments.take()?;
                    full.extend_from_slice(data);
                    batch(&full, visit)?;
                }
                _ => return None,
            }
        }
        if block.iter().any(|&byte| byte != 0) {
            return None;
        }
    }
    fragments.is_none().then_some(())
}

fn batch(mut data: &[u8], visit: &mut Visit<'_>) -> Option<()> {
    let start = u64::from_le_bytes(fixed(&mut data)?);
    let count = u32_le(&mut data)?;
    for i in 0..count {
        let kind = *data.split_off_first()?;
        let key_len = number(&mut data)?;
        let key = take(&mut data, key_len)?;
        let value = match kind {
            0 => None,
            1 => {
                let len = number(&mut data)?;
                Some(take(&mut data, len)?)
            }
            _ => return None,
        };
        visit(start.checked_add(i.into())?, key, value);
    }
    data.is_empty().then_some(())
}

pub(super) fn table(bytes: &[u8], visit: &mut Visit<'_>) -> Option<()> {
    let (blocks, mut footer) = bytes.split_at_checked(bytes.len().checked_sub(48)?)?;
    if !footer.ends_with(&0xdb4775248b80fb57u64.to_le_bytes()) {
        return None;
    }
    number(&mut footer)?; // unused metaindex offset and length
    number(&mut footer)?;
    let index = block(blocks, footer, &mut 0)?;
    let mut end = 0;
    let mut budget = 64 * 1024 * 1024usize;
    entries(&index, |_, handle| {
        let data = block(blocks, handle, &mut end)?;
        budget = budget.checked_sub(data.len())?;
        entries(&data, |key, value| {
            let (key, tag) = key.split_last_chunk()?;
            let tag = u64::from_le_bytes(*tag);
            let value = match tag as u8 {
                0 => None,
                1 => Some(value),
                _ => return None,
            };
            visit(tag >> 8, key, value);
            Some(())
        })
    })
}

fn block<'a>(bytes: &'a [u8], mut handle: &[u8], end: &mut usize) -> Option<Cow<'a, [u8]>> {
    let start = number(&mut handle)?;
    if start < *end {
        return None;
    }
    let mut content = bytes.get(start..)?;
    let size = number(&mut handle)?;
    let raw = take(&mut content, size.checked_add(1)?)?;
    verified(raw, u32_le(&mut content)?)?;
    *end = bytes.len() - content.len();
    let (&codec, data) = raw.split_last()?;
    match codec {
        0 => Some(Cow::Borrowed(data)),
        1 => snappy(data).map(Cow::Owned),
        _ => None,
    }
}

// Decode prefix-compressed entries sequentially, excluding the restart array.
fn entries(data: &[u8], mut visit: impl FnMut(&[u8], &[u8]) -> Option<()>) -> Option<()> {
    let (data, restarts) = data.split_last_chunk()?;
    let count = u32::from_le_bytes(*restarts) as usize;
    let mut data = data.get(..data.len().checked_sub(count.checked_mul(4)?)?)?;
    let mut key = Vec::new();
    while !data.is_empty() {
        let shared = number(&mut data)?;
        let suffix = number(&mut data)?;
        let len = number(&mut data)?;
        if shared > key.len() {
            return None;
        }
        key.truncate(shared);
        key.extend_from_slice(take(&mut data, suffix)?);
        visit(&key, take(&mut data, len)?)?;
    }
    Some(())
}

// Raw Snappy block (google/snappy format_description.txt). Copies can overlap.
fn snappy(mut data: &[u8]) -> Option<Vec<u8>> {
    let size = number(&mut data)?;
    if size > 32 * 1024 * 1024 {
        return None;
    }
    let mut out = Vec::with_capacity(size);
    while let Some(&tag) = data.split_off_first() {
        let n = usize::from(tag >> 2);
        let (len, offset) = match tag & 3 {
            0 => {
                let len = if n < 60 {
                    n + 1
                } else {
                    let mut bytes = [0; 4];
                    bytes[..n - 59].copy_from_slice(take(&mut data, n - 59)?);
                    (u32::from_le_bytes(bytes) as usize).checked_add(1)?
                };
                if len > size - out.len() {
                    return None;
                }
                out.extend_from_slice(take(&mut data, len)?);
                continue;
            }
            1 => (
                (n & 7) + 4,
                ((n >> 3) << 8) | usize::from(*data.split_off_first()?),
            ),
            2 => (n + 1, usize::from(u16::from_le_bytes(fixed(&mut data)?))),
            _ => (n + 1, u32_le(&mut data)? as usize),
        };
        if offset == 0 || offset > out.len() || len > size - out.len() {
            return None;
        }
        for _ in 0..len {
            out.push(out[out.len() - offset]);
        }
    }
    (out.len() == size).then_some(out)
}

#[test]
fn snappy_literals_and_overlapping_copies_are_bounded() {
    // "ab" followed by three four-byte copies using the three offset widths.
    assert_eq!(
        snappy(&[14, 4, b'a', b'b', 1, 2, 14, 2, 0, 15, 2, 0, 0, 0]).unwrap(),
        b"ababababababab"
    );
    let long = [&[61, 240, 60][..], &[b'x'; 61]].concat();
    assert_eq!(snappy(&long).unwrap(), [b'x'; 61]);
    assert!(snappy(&[4, 1, 0]).is_none());
    assert!(snappy(&[4, 1, 2]).is_none());
    assert!(snappy(&[1, 4, 0, 0]).is_none());
    assert!(snappy(&[255, 255, 255, 255, 15]).is_none());
}
