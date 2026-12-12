pub mod tabs;

#[cfg(test)]
mod tests {
    use super::tabs::*;
    #[test]
    fn back_tracks_navigation() {
        let mut tab = Tab::default();
        assert!(!tab.back_enabled());
        tab.navigate(SAMPLE);
        assert!(tab.back_enabled());
    }
    #[test]
    fn back_disables_at_start() {
        let mut tab = Tab::default();
        tab.navigate(SAMPLE);
        tab.step(false);
        assert!(!tab.back_enabled());
        assert!(tab.forward_enabled());
    }
}
