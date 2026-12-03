use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

fn main() {
    let _ = Command::new("/usr/bin/pkill").args(["-x", "splash"]).status();

    // Uruchomienie uslug sprzetowych i szyny D-Bus dla trybu graficznego
    let _ = Command::new("/sbin/udevd").arg("--daemon").status();
    let _ = Command::new("/sbin/udevadm").args(["trigger", "--action=add"]).status();
    let _ = Command::new("/sbin/udevadm").arg("settle").status();
    let _ = fs::create_dir_all("/run/dbus");
    let _ = Command::new("/usr/bin/dbus-daemon").args(["--system", "--fork"]).status();
    let _ = Command::new("/usr/sbin/NetworkManager").spawn();
    let _ = Command::new("/usr/sbin/NetworkManager").spawn();

    // Tworzymy graficzny kreator pierwszego konta (OOBE) dla sesji Xfce
    let oobe_script = r#"#!/bin/sh
if [ ! -f /etc/macromag_setup_done ] && [ "$(id -u)" = "1000" ]; then
    U=$(zenity --entry --title="Welcome to MacroMag OS" --text="Enter your new username (e.g. adrian):" --entry-text="adrian")
    [ -z "$U" ] && U="adrian"
    P=$(zenity --password --title="Set password for $U")
    [ -z "$P" ] && P="1234"
    sudo /usr/sbin/usermod -l "$U" -d "/home/$U" -m macromag 2>/dev/null || true
    echo "$U:$P" | sudo /usr/sbin/chpasswd
    echo "root:$P" | sudo /usr/sbin/chpasswd
    sudo touch /etc/macromag_setup_done
    zenity --info --title="Setup Complete!" --text="Account $U created! Welcome to MacroMag OS."
fi
"#;
    let _ = fs::create_dir_all("/usr/local/bin");
    let _ = fs::write("/usr/local/bin/macromag-oobe.sh", oobe_script);
    let _ = fs::set_permissions("/usr/local/bin/macromag-oobe.sh", fs::Permissions::from_mode(0o755));

    // Przygotowanie domyslnego konta startowego pod LightDM
    if !Path::new("/etc/macromag_user_init").exists() {
        let _ = fs::create_dir_all("/home/macromag");
        let _ = Command::new("/bin/sh").args(["-c", r#"
            grep -q "^macromag:" /etc/passwd || echo "macromag:x:1000:1000:MacroMag User:/home/macromag:/bin/vos" >> /etc/passwd
            grep -q "^macromag:" /etc/shadow || echo "macromag:macromag:19000:0:99999:7:::" >> /etc/shadow
            grep -q "^wheel:" /etc/group || echo "wheel:x:10:macromag" >> /etc/group
            echo "macromag:macromag" | /usr/sbin/chpasswd 2>/dev/null || true
            cp -rn /etc/skel/. /home/macromag/ 2>/dev/null || true
            mkdir -p /home/macromag/.config/autostart
            printf "[Desktop Entry]\nType=Application\nName=MacroMag Setup\nExec=/usr/local/bin/macromag-oobe.sh\n" > /home/macromag/.config/autostart/oobe.desktop
            chown -R 1000:1000 /home/macromag
            chmod 644 /etc/resolv.conf 2>/dev/null || true
        "#]).status();
        let _ = fs::write("/etc/macromag_user_init", "1");
    }

    // Uruchomienie graficznego ekranu logowania LightDM (jak w Ubuntu!)
    if Path::new("/usr/sbin/lightdm").exists() {
        let _ = Command::new("/usr/sbin/lightdm").exec();
    } else {
        let _ = Command::new("/bin/vos").arg("--shell").exec();
    }
}
