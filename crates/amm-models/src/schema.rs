//! JSON 스키마 공통 규칙.
use serde::{Deserialize, Deserializer, de::Error};

// serde의 구조체 기본 구현은 필드 순서대로 된 배열도 허용한다.
// 객체만 받도록 map 진입점을 쓰고, 필드 검사는 derive에 맡긴다.
macro_rules! object {
    ($name:ident) => {
        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Object;
                impl<'de> serde::de::Visitor<'de> for Object {
                    type Value = $name;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str(stringify!($name))
                    }
                    fn visit_map<M: serde::de::MapAccess<'de>>(
                        self,
                        map: M,
                    ) -> Result<Self::Value, M::Error> {
                        $name::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    }
                }
                deserializer.deserialize_map(Object)
            }
        }
    };
}
pub(crate) use object;

// .optional()은 생략할 수 있지만 null은 허용하지 않는다.
pub fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

pub fn integer<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let n = f64::deserialize(d)?;
    if n.fract() != 0. || n.abs() > 9_007_199_254_740_991.0 {
        return Err(D::Error::custom("expected safe integer"));
    }
    Ok(n as i64)
}

pub fn nonempty<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = String::deserialize(d)?;
    if s.is_empty() {
        Err(D::Error::custom("empty string"))
    } else {
        Ok(s)
    }
}
