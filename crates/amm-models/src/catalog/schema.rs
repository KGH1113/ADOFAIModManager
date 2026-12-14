//! TUF 목록과 상세 응답 DTO. 목록은 상세 전용 필드를 무시한다.
use crate::schema::{integer, nonempty, object};
use serde::{Deserialize, Deserializer, de::Error};
fn nonnegative<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let n = Option::<f64>::deserialize(d)?;
    if n.is_some_and(|v| v < 0.) {
        return Err(D::Error::custom("negative counter"));
    }
    Ok(n)
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(remote = "Self")]
pub struct Tag {
    #[serde(deserialize_with = "integer")]
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
}
object!(Tag);
#[derive(Deserialize)]
#[serde(remote = "Self")]
pub struct Assignee {
    pub name: Option<String>,
}
object!(Assignee);
#[derive(Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Version {
    #[serde(deserialize_with = "integer")]
    pub id: i64,
    #[serde(deserialize_with = "nonempty")]
    pub version: String,
    pub download_url: Option<String>,
    pub github_url: Option<String>,
    pub notes: Option<String>,
    pub released_at: Option<String>,
    pub source: Option<String>,
}
object!(Version);
#[derive(Deserialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Entry {
    #[serde(deserialize_with = "integer")]
    pub id: i64,
    #[serde(deserialize_with = "nonempty")]
    pub slug: String,
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub creator_username: Option<String>,
    pub source_uploaded_at: Option<String>,
    pub download_url: Option<String>,
    pub image_url: Option<String>,
    pub project_url: Option<String>,
    pub deprecated_after: Option<String>,
    pub is_pinned: Option<bool>,
    #[serde(default, deserialize_with = "nonnegative")]
    pub likes: Option<f64>,
    #[serde(default, deserialize_with = "nonnegative")]
    pub download_count: Option<f64>,
    pub tags: Option<Vec<Tag>>,
    pub assignees: Option<Vec<Assignee>>,
}
object!(Entry);
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    #[serde(flatten)]
    pub entry: Entry,
    pub versions: Option<Vec<Version>>,
    pub latest_version: Option<Version>,
}
#[derive(Deserialize)]
#[serde(remote = "Self")]
pub struct Envelope {
    #[serde(rename = "mod")]
    pub detail: Detail,
}
object!(Envelope);
