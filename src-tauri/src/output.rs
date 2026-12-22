//! When a change of sound output should pause, so music never moves to the speakers.

/// The output Windows was using.
#[derive(Debug, Default)]
pub struct Output(Option<String>);

impl Output {
    pub fn new(current: Option<String>) -> Self {
        Self(current)
    }

    /// Windows now plays on `id`. Pause only if the previous output is gone (unplugged
    /// or disconnected), not when the user merely picked another one.
    pub fn default_changed(
        &mut self,
        id: Option<String>,
        is_active: impl Fn(&str) -> bool,
    ) -> bool {
        let previous = std::mem::replace(&mut self.0, id);
        matches!(previous, Some(p) if Some(&p) != self.0.as_ref() && !is_active(&p))
    }

    /// The device in use stopped being active; Windows may not have switched yet.
    pub fn state_changed(&self, id: &str, active: bool) -> bool {
        !active && self.0.as_deref() == Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_when_the_output_in_use_disappears_but_not_on_a_manual_switch() {
        let mut output = Output::new(Some("headphones".into()));
        assert!(!output.default_changed(Some("speakers".into()), |_| true));
        assert!(!output.default_changed(Some("headphones".into()), |_| true));
        assert!(output.state_changed("headphones", false));
        assert!(!output.state_changed("speakers", false));
        assert!(output.default_changed(Some("speakers".into()), |id| id != "headphones"));
        assert!(!output.default_changed(Some("speakers".into()), |_| false));
    }
}
