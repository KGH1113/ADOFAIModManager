//! 바깥 값. `update`는 시계나 운영체제를 직접 읽지 않고 이 값만 읽는다.
use crate::Platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Env {
    /// 현재 시각(밀리초). 시작 후 경과 시간이든 에포크든 호출자가 정한다.
    pub now_ms: u64,
    pub platform: Platform,
    /// 미리보기 장면이면 true. 바깥으로 나가는 Effect는 실행되지 않는다.
    pub preview: bool,
}
