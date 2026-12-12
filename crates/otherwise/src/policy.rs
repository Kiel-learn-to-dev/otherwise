#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectionReason {
    ActiveTab,
    PlayingMedia,
    DirtyForm,
    ActiveIo,
    UnknownState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSafety {
    Protected(ProtectionReason),
    SafeToDiscard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabSignals {
    pub is_active: bool,
    pub media_active: bool,
    pub dirty_form: bool,
    pub active_io: bool,
    pub safety_known: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryPressure {
    pub used_bytes: u64,
    pub budget_bytes: u64,
    pub per_tab_estimate_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReclaimReport {
    pub frames_cleared: usize,
    pub tabs_discarded: usize,
    pub protected_tabs: usize,
}

pub fn classify_tab(signals: TabSignals) -> TabSafety {
    if signals.is_active {
        return TabSafety::Protected(ProtectionReason::ActiveTab);
    }
    if signals.media_active {
        return TabSafety::Protected(ProtectionReason::PlayingMedia);
    }
    if signals.dirty_form {
        return TabSafety::Protected(ProtectionReason::DirtyForm);
    }
    if signals.active_io {
        return TabSafety::Protected(ProtectionReason::ActiveIo);
    }
    if !signals.safety_known {
        return TabSafety::Protected(ProtectionReason::UnknownState);
    }
    TabSafety::SafeToDiscard
}
