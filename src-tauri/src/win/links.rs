//! Tells Windows, for this user, which program opens a kind of link.

use std::path::Path;

use windows_registry::CURRENT_USER;

pub fn register(scheme: &str, exe: &Path) -> windows_registry::Result<()> {
    let exe = exe.display();
    let key = CURRENT_USER.create(format!(r"Software\Classes\{scheme}"))?;
    key.set_string("", "URL:Kumo")?;
    key.set_string("URL Protocol", "")?;
    key.create("DefaultIcon")?
        .set_string("", format!("\"{exe}\",0"))?;
    key.create(r"shell\open\command")?
        .set_string("", format!("\"{exe}\" \"%1\""))
}
