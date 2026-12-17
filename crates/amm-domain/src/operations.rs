//! 페이지 사이에서 공유하는 변경 작업 잠금과 알림.
#[derive(Default, Debug, Clone)]
pub struct Operations {
    label: Option<&'static str>,
    /// 엔진이 보낸 상세 정보나 오류 코드. 사용자에게는 error_key를 번역한다.
    pub error: Option<String>,
    pub notice: Option<&'static str>,
}
impl Operations {
    pub fn busy(&self) -> bool {
        self.label.is_some()
    }
    pub fn label(&self) -> Option<&'static str> {
        self.label
    }
    pub fn locked(&self, pending_import: bool) -> bool {
        self.busy() || pending_import
    }
    /// IPC 요청 직전에 동기적으로 잠근다. 이미 잠겼을 때는 기존 오류와 알림도 유지한다.
    pub fn begin(&mut self, key: &'static str) -> bool {
        if self.busy() {
            return false;
        }
        self.label = Some(key);
        self.notice = None;
        self.error = None;
        true
    }
    pub fn finish(&mut self, error: Option<String>) {
        self.label = None;
        if let Some(message) = error
            && message != "cancelled"
        {
            self.error = Some(message)
        }
    }
    pub fn error_key(&self) -> Option<&'static str> {
        Some(match self.error.as_deref()? {
            "choose_game" => "error.choose_game",
            "invalid_game" => "error.invalid_game",
            "game_running" => "error.game_running",
            "download_unavailable" => "error.download_unavailable",
            "mods.update.archiveMismatch" => "mods.update.archiveMismatch",
            "onboarding.recommend.archiveMismatch" => "onboarding.recommend.archiveMismatch",
            "onboarding.keys.saveFailed" => "onboarding.keys.saveFailed",
            _ => "operation.failed",
        })
    }
}
/// UI가 처리할 캐시 갱신 요청. 여러 변경은 한 번에 처리할 수 있다.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    pub cancel_status: bool,
    pub reload_status: bool,
    pub reload_all_installations: bool,
    pub reload_logs: bool,
}
