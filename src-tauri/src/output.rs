//! Which sound output to use, and when a change of it should pause, so music never
//! moves to the speakers.

use serde::Serialize;

/// An output the user can choose.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
}

/// The device to open: the remembered one while it is there, else `None`, the
/// system's default.
pub fn pick<'a>(remembered: Option<&str>, present: &'a [OutputDevice]) -> Option<&'a str> {
    let remembered = remembered?;
    present
        .iter()
        .find(|d| d.id == remembered)
        .map(|d| d.id.as_str())
}

/// The output Windows was using.
#[derive(Debug, Default)]
pub struct Output(Option<String>);

impl Output {
    pub fn new(current: Option<String>) -> Self {
        Self(current)
    }

    /// Windows now plays on `id` by default. Pause only if the previous default is gone
    /// (unplugged or disconnected), not when the user merely picked another one, and
    /// not while Kumo is on a device the user chose (`chosen`).
    pub fn default_changed(
        &mut self,
        id: Option<String>,
        chosen: Option<&str>,
        is_active: impl Fn(&str) -> bool,
    ) -> bool {
        let previous = std::mem::replace(&mut self.0, id);
        !chosen.is_some_and(&is_active)
            && matches!(previous, Some(p) if Some(&p) != self.0.as_ref() && !is_active(&p))
    }

    /// The device in use stopped being active; Windows may not have switched yet.
    pub fn state_changed(
        &self,
        id: &str,
        active: bool,
        chosen: Option<&str>,
        is_active: impl Fn(&str) -> bool,
    ) -> bool {
        !active
            && (chosen == Some(id)
                || (self.0.as_deref() == Some(id) && !chosen.is_some_and(is_active)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_when_the_output_in_use_disappears_but_not_on_a_manual_switch() {
        let mut output = Output::new(Some("headphones".into()));
        assert!(!output.default_changed(Some("speakers".into()), None, |_| true));
        assert!(!output.default_changed(Some("headphones".into()), None, |_| true));
        assert!(output.state_changed("headphones", false, None, |_| true));
        assert!(!output.state_changed("speakers", false, None, |_| true));
        assert!(output.default_changed(Some("speakers".into()), None, |id| id != "headphones"));
        assert!(!output.default_changed(Some("speakers".into()), None, |_| false));
    }

    #[test]
    fn with_a_chosen_device_only_that_one_matters() {
        let mut output = Output::new(Some("speakers".into()));
        let usb = Some("usb");
        // The default going away does not touch what plays on the chosen device.
        assert!(!output.state_changed("speakers", false, usb, |_| true));
        assert!(output.state_changed("usb", false, usb, |_| false));
        assert!(!output.default_changed(Some("hdmi".into()), usb, |id| id != "speakers"));
        // A chosen device that is not there: the default is what is in use.
        assert!(output.state_changed("hdmi", false, usb, |id| id != "usb"));
    }

    #[test]
    fn a_remembered_device_that_is_gone_means_the_default() {
        let present = [OutputDevice {
            id: "usb".into(),
            name: "USB".into(),
        }];
        assert_eq!(pick(Some("usb"), &present), Some("usb"));
        assert_eq!(pick(Some("bluetooth"), &present), None);
        assert_eq!(pick(None, &present), None);
    }
}
