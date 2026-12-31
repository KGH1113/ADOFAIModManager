//! The guide's clips are AV1 in an IVF container (`packaging/encode-onboarding-clips.sh`),
//! decoded in-process by rav1d. This file holds the two small pieces around it: reading the
//! container, and turning a decoded picture into the BGRA that GPUI paints.
use image::{Frame, RgbaImage};
use rav1d::{
    Dav1dResult,
    include::dav1d::{
        data::Dav1dData,
        dav1d::{Dav1dContext, Dav1dSettings},
        headers::{DAV1D_MC_BT470BG, DAV1D_MC_BT709, DAV1D_PIXEL_LAYOUT_I420},
        picture::Dav1dPicture,
    },
    src::lib::{
        dav1d_close, dav1d_data_create, dav1d_default_settings, dav1d_flush, dav1d_get_picture,
        dav1d_open, dav1d_picture_unref, dav1d_send_data,
    },
};
use std::{borrow::Cow, mem::MaybeUninit, ops::Range, ptr::NonNull, slice};

/// One compressed frame of a clip.
pub(super) struct Packet<'a> {
    /// In ticks of the stream's time base.
    pub pts: i64,
    pub data: &'a [u8],
    /// The packet starts a coded sequence, so decoding can begin here.
    pub key: bool,
}

/// An IVF file: 32 bytes of header, then packets of a 12 byte header (size, pts) and data.
pub(super) struct Ivf<'a> {
    /// Seconds per tick.
    pub tick: f64,
    pub packets: Vec<Packet<'a>>,
}

impl<'a> Ivf<'a> {
    pub fn parse(bytes: &'a [u8]) -> Option<Self> {
        if bytes.get(..4)? != b"DKIF" || bytes.get(8..12)? != b"AV01" {
            return None;
        }
        let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let head = usize::from(u16::from_le_bytes([bytes[6], bytes[7]]));
        let (rate, scale) = (word(16)?, word(20)?);
        if rate == 0 || scale == 0 {
            return None;
        }
        let mut packets = Vec::new();
        let mut at = head;
        while at < bytes.len() {
            let size = word(at)? as usize;
            let pts = i64::from_le_bytes(bytes.get(at + 4..at + 12)?.try_into().ok()?);
            let data = bytes.get(at + 12..at + 12 + size)?;
            packets.push(Packet {
                pts,
                data,
                key: starts_sequence(data),
            });
            at += 12 + size;
        }
        Some(Self {
            tick: f64::from(scale) / f64::from(rate),
            packets,
        })
    }
    /// How long each frame stays on screen, in seconds. The last one lasts as long as the one
    /// before it.
    pub fn delays(&self) -> Vec<f64> {
        let mut delays: Vec<f64> = self
            .packets
            .windows(2)
            .map(|pair| (pair[1].pts - pair[0].pts) as f64 * self.tick)
            .collect();
        delays.push(delays.last().copied().unwrap_or(0.));
        delays
    }
}

/// Whether a temporal unit carries a sequence header, which an encoder writes at every
/// keyframe it can restart from.
fn starts_sequence(mut unit: &[u8]) -> bool {
    while let Some(&head) = unit.first() {
        let (kind, sized) = ((head >> 3) & 15, head & 2 != 0);
        let extension = usize::from(head & 4 != 0);
        if kind == 1 {
            return true;
        }
        if !sized {
            return false;
        }
        // The size is a little-endian base 128 number after the header.
        let (mut size, mut shift, mut at) = (0usize, 0, 1 + extension);
        loop {
            let Some(&byte) = unit.get(at) else {
                return false;
            };
            size |= usize::from(byte & 0x7f) << shift;
            shift += 7;
            at += 1;
            if byte & 0x80 == 0 || shift > 28 {
                break;
            }
        }
        match unit.get(at + size..) {
            Some(rest) => unit = rest,
            None => return false,
        }
    }
    false
}

/// One OBU of a temporal unit: its type, where it lies as a whole, and where its payload does.
struct Obu {
    kind: u8,
    whole: Range<usize>,
    payload: Range<usize>,
}

/// The OBUs of a temporal unit. `None` when one has no size field, which this encoder never
/// writes.
fn obus(unit: &[u8]) -> Option<Vec<Obu>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < unit.len() {
        let head = unit[at];
        if head & 2 == 0 {
            return None;
        }
        let mut body = at + 1 + usize::from(head & 4 != 0);
        let (mut size, mut shift) = (0usize, 0);
        loop {
            let byte = *unit.get(body)?;
            size |= usize::from(byte & 0x7f) << shift;
            shift += 7;
            body += 1;
            if byte & 0x80 == 0 {
                break;
            }
            if shift > 28 {
                return None;
            }
        }
        let end = body.checked_add(size).filter(|end| *end <= unit.len())?;
        found.push(Obu {
            kind: (head >> 3) & 15,
            whole: at..end,
            payload: body..end,
        });
        at = end;
    }
    Some(found)
}

/// Reads bits, most significant first.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, count: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..count {
            let byte = *self.data.get(self.at / 8)?;
            value = value << 1 | u32::from(byte >> (7 - self.at % 8) & 1);
            self.at += 1;
        }
        Some(value)
    }
    fn flag(&mut self) -> Option<bool> {
        self.take(1).map(|bit| bit != 0)
    }
    fn skip(&mut self, count: u32) -> Option<()> {
        self.take(count).map(drop)
    }
}

/// The few sequence header fields that tell where `refresh_frame_flags` sits in a frame header.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sequence {
    id_len: Option<u32>,
    /// `seq_force_screen_content_tools`: 0, 1, or 2 for "per frame".
    screen_content_tools: u32,
    /// `seq_force_integer_mv`: 0, 1, or 2 for "per frame".
    integer_mv: u32,
    order_hint_bits: u32,
}

impl Sequence {
    /// Reads a sequence header OBU payload. Streams with timing models or still pictures, which
    /// this encoder never writes, give `None`.
    fn parse(payload: &[u8]) -> Option<Self> {
        let mut bits = Bits {
            data: payload,
            at: 0,
        };
        bits.skip(3)?; // seq_profile
        bits.skip(1)?; // still_picture
        if bits.flag()? {
            return None; // reduced_still_picture_header
        }
        if bits.flag()? {
            return None; // timing_info_present_flag
        }
        let initial_display_delay = bits.flag()?;
        for _ in 0..=bits.take(5)? {
            bits.skip(12)?; // operating_point_idc
            if bits.take(5)? > 7 {
                bits.skip(1)?; // seq_tier
            }
            if initial_display_delay && bits.flag()? {
                bits.skip(4)?;
            }
        }
        let (width_bits, height_bits) = (bits.take(4)? + 1, bits.take(4)? + 1);
        bits.skip(width_bits + height_bits)?;
        let id_len = if bits.flag()? {
            let delta = bits.take(4)? + 2;
            let additional = bits.take(3)? + 1;
            Some(additional + delta)
        } else {
            None
        };
        bits.skip(3)?; // use_128x128_superblock, enable_filter_intra, enable_intra_edge_filter
        bits.skip(4)?; // interintra, masked_compound, warped_motion, dual_filter
        let order_hint = bits.flag()?;
        if order_hint {
            bits.skip(2)?; // enable_jnt_comp, enable_ref_frame_mvs
        }
        let screen_content_tools = if bits.flag()? { 2 } else { bits.take(1)? };
        let integer_mv = if screen_content_tools > 0 {
            if bits.flag()? { 2 } else { bits.take(1)? }
        } else {
            2
        };
        let order_hint_bits = if order_hint { bits.take(3)? + 1 } else { 0 };
        Some(Self {
            id_len,
            screen_content_tools,
            integer_mv,
            order_hint_bits,
        })
    }

    /// Whether a frame header OBU payload describes a frame that is shown the moment it is
    /// decoded and that no other frame will ever predict from: an inter frame that refreshes
    /// none of the eight reference slots.
    fn is_unreferenced(&self, header: &[u8]) -> Option<bool> {
        let mut bits = Bits {
            data: header,
            at: 0,
        };
        if bits.flag()? {
            return Some(false); // show_existing_frame
        }
        let kind = bits.take(2)?;
        let shown = bits.flag()?;
        if !shown || kind != 1 {
            return Some(false);
        }
        let error_resilient = bits.flag()?;
        bits.skip(1)?; // disable_cdf_update
        let tools = if self.screen_content_tools == 2 {
            u32::from(bits.flag()?)
        } else {
            self.screen_content_tools
        };
        if tools > 0 && self.integer_mv == 2 {
            bits.skip(1)?; // force_integer_mv
        }
        if let Some(len) = self.id_len {
            bits.skip(len)?; // current_frame_id
        }
        bits.skip(1)?; // frame_size_override_flag
        bits.skip(self.order_hint_bits)?;
        if !error_resilient {
            bits.skip(3)?; // primary_ref_frame
        }
        Some(bits.take(8)? == 0)
    }
}

/// Drops the frames that nothing refers to from a temporal unit, so that a clip plays at half
/// its frame rate for about half the work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thinner {
    sequence: Sequence,
}

impl Thinner {
    /// Finds the sequence header in the first keyframe.
    pub fn new(packets: &[Packet]) -> Option<Self> {
        let unit = packets.iter().find(|packet| packet.key)?.data;
        let header = obus(unit)?.into_iter().find(|obu| obu.kind == 1)?;
        Some(Self {
            sequence: Sequence::parse(&unit[header.payload])?,
        })
    }

    /// The unit without its unreferenced frames, or `None` when no frame is left in it.
    pub fn thin<'a>(&self, unit: &'a [u8]) -> Option<Cow<'a, [u8]>> {
        let Some(parts) = obus(unit) else {
            return Some(Cow::Borrowed(unit));
        };
        let mut dropping = false;
        let mut thinned = Vec::new();
        let mut frames = 0;
        for obu in &parts {
            let kind = obu.kind;
            let drop = match kind {
                3 | 6 => {
                    let unreferenced = self
                        .sequence
                        .is_unreferenced(&unit[obu.payload.clone()])
                        .unwrap_or(false);
                    dropping = unreferenced && kind == 3;
                    unreferenced
                }
                4 => dropping,
                _ => {
                    dropping = false;
                    false
                }
            };
            if !drop {
                thinned.extend_from_slice(&unit[obu.whole.clone()]);
                frames += usize::from(matches!(kind, 3 | 6));
            }
        }
        if frames == 0 {
            None
        } else if thinned.len() == unit.len() {
            Some(Cow::Borrowed(unit))
        } else {
            Some(Cow::Owned(thinned))
        }
    }
}

/// A decoded picture as the BGRA frame GPUI paints.
pub(super) struct Picture {
    pub pts: i64,
    pub frame: Frame,
}

/// Allow parallel work within a frame. Decoding multiple frames in parallel would keep
/// a second set of scratch buffers for each clip, in addition to the player's lookahead.
const THREADS: i32 = 2;
const FRAME_DELAY: i32 = 1;

pub(super) struct Decoder {
    context: Dav1dContext,
}

impl Decoder {
    pub fn new() -> Option<Self> {
        let mut settings = MaybeUninit::<Dav1dSettings>::uninit();
        let mut context = None;
        // SAFETY: `dav1d_default_settings` fills in every field of the settings it is given.
        // `dav1d_open` takes the settings and a place for the context, both valid here.
        let opened = unsafe {
            dav1d_default_settings(NonNull::new(settings.as_mut_ptr())?);
            let mut settings = settings.assume_init();
            settings.n_threads = THREADS;
            settings.max_frame_delay = FRAME_DELAY;
            dav1d_open(NonNull::new(&mut context), NonNull::new(&mut settings))
        };
        (opened == Dav1dResult(0)).then_some(())?;
        Some(Self { context: context? })
    }

    /// Starts over at the next keyframe.
    pub fn flush(&mut self) {
        // SAFETY: the context comes from `dav1d_open` and is closed only on drop.
        unsafe { dav1d_flush(self.context) }
    }

    /// Feeds one packet and calls `out` for every picture that is ready, in display order. A
    /// picture may come a few packets later, since the decoder works on several at once.
    /// Pictures whose time `want` refuses are decoded but not converted or passed on.
    pub fn send(
        &mut self,
        packet: &Packet,
        want: &dyn Fn(i64) -> bool,
        out: &mut impl FnMut(Picture),
    ) -> Result<(), ()> {
        // SAFETY: zero is a valid empty `Dav1dData`. `dav1d_data_create` allocates `size`
        // bytes behind the pointer it returns, which the copy fills.
        let mut data = unsafe {
            let mut data = MaybeUninit::<Dav1dData>::zeroed().assume_init();
            let buffer = dav1d_data_create(NonNull::new(&mut data), packet.data.len());
            if buffer.is_null() {
                return Err(());
            }
            std::ptr::copy_nonoverlapping(packet.data.as_ptr(), buffer, packet.data.len());
            data.m.timestamp = packet.pts;
            data
        };
        loop {
            // SAFETY: the context is open and `data` is a valid buffer from `dav1d_data_create`;
            // rav1d takes what it consumes and leaves the rest in `data`.
            let sent = unsafe { dav1d_send_data(Some(self.context), NonNull::new(&mut data)) };
            if sent != Dav1dResult(0) && sent != again() {
                return Err(());
            }
            self.pictures(want, out)?;
            if data.sz == 0 {
                return Ok(());
            }
        }
    }

    /// The pictures still inside the decoder, after the last packet.
    pub fn drain(
        &mut self,
        want: &dyn Fn(i64) -> bool,
        out: &mut impl FnMut(Picture),
    ) -> Result<(), ()> {
        self.pictures(want, out)
    }

    fn pictures(
        &mut self,
        want: &dyn Fn(i64) -> bool,
        out: &mut impl FnMut(Picture),
    ) -> Result<(), ()> {
        loop {
            let mut picture = MaybeUninit::<Dav1dPicture>::zeroed();
            // SAFETY: the context is open; `picture` is zeroed, which is how rav1d expects an
            // empty picture to look.
            let got = unsafe {
                dav1d_get_picture(Some(self.context), NonNull::new(picture.as_mut_ptr()))
            };
            if got != Dav1dResult(0) {
                return if got == again() { Ok(()) } else { Err(()) };
            }
            // SAFETY: `dav1d_get_picture` succeeded, so the picture is initialized.
            let mut picture = unsafe { picture.assume_init() };
            let converted = want(picture.m.timestamp).then(|| convert(&picture));
            // SAFETY: the picture came from `dav1d_get_picture` and is released once.
            unsafe { dav1d_picture_unref(NonNull::new(&mut picture)) };
            if let Some(converted) = converted {
                out(converted.ok_or(())?);
            }
        }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        let mut context = Some(self.context);
        // SAFETY: closes the context from `dav1d_open` exactly once.
        unsafe { dav1d_close(NonNull::new(&mut context)) }
    }
}

/// `-EAGAIN`: the decoder wants more data, or the caller must take its pictures first.
fn again() -> Dav1dResult {
    Dav1dResult(-libc::EAGAIN)
}

/// 8-bit 4:2:0 only, which is what the encoder script writes.
fn convert(picture: &Dav1dPicture) -> Option<Picture> {
    if picture.p.layout != DAV1D_PIXEL_LAYOUT_I420 || picture.p.bpc != 8 {
        return None;
    }
    let (width, height) = (picture.p.w as usize, picture.p.h as usize);
    let (strides, planes) = (picture.stride, picture.data);
    let chroma_rows = height.div_ceil(2);
    // SAFETY: an 8-bit I420 picture has a luma plane of `height` rows and two chroma planes
    // of `chroma_rows`, each row `stride` bytes apart, valid until the picture is released.
    let (y, u, v) = unsafe {
        (
            slice::from_raw_parts(
                planes[0]?.as_ptr().cast::<u8>(),
                strides[0].unsigned_abs() * height,
            ),
            slice::from_raw_parts(
                planes[1]?.as_ptr().cast::<u8>(),
                strides[1].unsigned_abs() * chroma_rows,
            ),
            slice::from_raw_parts(
                planes[2]?.as_ptr().cast::<u8>(),
                strides[1].unsigned_abs() * chroma_rows,
            ),
        )
    };
    let (range, matrix) = picture
        .seq_hdr
        .map(|header| {
            // SAFETY: the sequence header lives as long as the picture that references it.
            let header = unsafe { header.as_ref() };
            let range = if header.color_range != 0 {
                yuv::YuvRange::Full
            } else {
                yuv::YuvRange::Limited
            };
            let matrix = match header.mtrx {
                m if m == DAV1D_MC_BT470BG => yuv::YuvStandardMatrix::Bt601,
                m if m == DAV1D_MC_BT709 => yuv::YuvStandardMatrix::Bt709,
                _ => yuv::YuvStandardMatrix::Bt709,
            };
            (range, matrix)
        })
        .unwrap_or((yuv::YuvRange::Limited, yuv::YuvStandardMatrix::Bt709));
    let planar = yuv::YuvPlanarImage {
        y_plane: y,
        y_stride: strides[0] as u32,
        u_plane: u,
        u_stride: strides[1] as u32,
        v_plane: v,
        v_stride: strides[1] as u32,
        width: width as u32,
        height: height as u32,
    };
    let mut bgra = vec![0; width * height * 4];
    yuv::yuv420_to_bgra(&planar, &mut bgra, (width * 4) as u32, range, matrix).ok()?;
    Some(Picture {
        pts: picture.m.timestamp,
        // The bytes are BGRA already; the buffer type only carries them to GPUI.
        frame: Frame::new(RgbaImage::from_raw(width as u32, height as u32, bgra)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ivf(packets: &[(i64, &[u8])]) -> Vec<u8> {
        let mut file = b"DKIF\0\0 \0AV01".to_vec();
        file.extend([0; 4]);
        file.extend(60u32.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        file.extend((packets.len() as u32).to_le_bytes());
        file.extend([0; 4]);
        for (pts, data) in packets {
            file.extend((data.len() as u32).to_le_bytes());
            file.extend(pts.to_le_bytes());
            file.extend(*data);
        }
        file
    }

    #[test]
    fn reads_packets_with_their_times_and_keyframes() {
        // A temporal delimiter, then a sequence header (type 1) with two bytes: a keyframe.
        let key = [0x12, 0x00, 0x0a, 0x02, 0xaa, 0xbb];
        // A temporal delimiter and a frame (type 6) of three bytes.
        let inter = [0x12, 0x00, 0x32, 0x03, 1, 2, 3];
        let file = ivf(&[(0, &key), (1, &inter), (2, &inter), (4, &key)]);
        let clip = Ivf::parse(&file).unwrap();
        assert!((clip.tick - 1. / 60.).abs() < 1e-12);
        assert_eq!(clip.packets.len(), 4);
        assert_eq!(
            clip.packets.iter().map(|p| p.key).collect::<Vec<_>>(),
            [true, false, false, true]
        );
        assert_eq!(clip.packets[3].data, key);
        // A dropped frame stretches the one before it; the last frame repeats the one before.
        let delays = clip.delays();
        assert_eq!(delays.len(), 4);
        assert!((delays[2] - 2. / 60.).abs() < 1e-12);
        assert!((delays[3] - 2. / 60.).abs() < 1e-12);
        assert!(Ivf::parse(b"RIFF").is_none());
        assert!(Ivf::parse(&file[..file.len() - 1]).is_none());
    }
}
