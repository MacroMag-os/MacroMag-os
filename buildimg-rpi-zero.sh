#!/usr/bin/env bash
set -euo pipefail

IMG_NAME="MacroMag-rpi-zero-armv6.img"
IMG_SIZE_MB=320
BOOT_SIZE_MB=64
TARGET="arm-unknown-linux-musleabihf"

BUILD_DIR="$(pwd)/build-rpi-zero"
BOOT_DIR="$BUILD_DIR/boot"
ROOTFS_DIR="$BUILD_DIR/rootfs"

rm -rf "$BUILD_DIR" "$IMG_NAME"
mkdir -p "$BOOT_DIR"          "$ROOTFS_DIR"/{bin,sbin,etc,proc,sys,dev,tmp,var/run,root,usr/bin,usr/sbin,lib/modules,lib/firmware/brcm,usr/share/udhcpc}

cargo build --release --target "$TARGET"

cp "target/$TARGET/release/vos" "$ROOTFS_DIR/init"
chmod +x "$ROOTFS_DIR/init"

if [ -f "target/$TARGET/release/mur" ]; then
    cp "target/$TARGET/release/mur" "$ROOTFS_DIR/usr/bin/mur"
    chmod +x "$ROOTFS_DIR/usr/bin/mur"
fi

[ -d "etc" ] && cp -r etc/* "$ROOTFS_DIR/etc/" || true
[ -d "root" ] && cp -r root/* "$ROOTFS_DIR/root/" || true
[ -f "fastfetch.txt" ] && cp "fastfetch.txt" "$ROOTFS_DIR/etc/fastfetch.txt" || true

curl -sL "https://busybox.net/downloads/binaries/1.35.0-armhf-linux-musl/busybox" -o "$ROOTFS_DIR/bin/busybox"
chmod +x "$ROOTFS_DIR/bin/busybox"
for cmd in sh ash ls cp mv rm mkdir rmdir cat echo mount umount ps kill dmesg ip ifconfig route ping udhcpc modprobe insmod lsmod depmod sleep grep awk sed cut tr; do
    ln -sf /bin/busybox "$ROOTFS_DIR/bin/$cmd"
done

cat << "DHCP" > "$ROOTFS_DIR/usr/share/udhcpc/default.script"
#!/bin/sh
[ -z "$1" ] && exit 1
case "$1" in
    deconfig)
        ip addr flush dev "$interface"
        ;;
    bound|renew)
        ip addr add "$ip/$mask" dev "$interface"
        if [ -n "$router" ]; then
            ip route del default 2>/dev/null || true
            for i in $router; do
                ip route add default via "$i" dev "$interface"
            done
        fi
        echo -n > /etc/resolv.conf
        for i in $dns; do
            echo "nameserver $i" >> /etc/resolv.conf
        done
        ;;
esac
exit 0
DHCP
chmod +x "$ROOTFS_DIR/usr/share/udhcpc/default.script"

BRCM_BASE="https://github.com/RPi-Distro/firmware-nonfree/raw/bookworm/debian/config/brcm80211/brcm"
for fw in brcmfmac43430-sdio.bin brcmfmac43430-sdio.txt brcmfmac43430-sdio.clm_blob; do
    curl -sL "$BRCM_BASE/$fw" -o "$ROOTFS_DIR/lib/firmware/brcm/$fw"
done
ln -sf brcmfmac43430-sdio.bin "$ROOTFS_DIR/lib/firmware/brcm/brcmfmac43430-sdio.raspberrypi,model-zero-w.bin"
ln -sf brcmfmac43430-sdio.txt "$ROOTFS_DIR/lib/firmware/brcm/brcmfmac43430-sdio.raspberrypi,model-zero-w.txt"

cat << "WIFI" > "$ROOTFS_DIR/usr/bin/wifi"
#!/bin/sh
set -e

modprobe brcmfmac 2>/dev/null || true
sleep 1
ip link set wlan0 up 2>/dev/null || true

case "${1:-}" in
    scan)
        echo "[MacroMag Wi-Fi] Skanowanie sieci..."
        if command -v iw >/dev/null 2>&1; then
            iw dev wlan0 scan | grep "SSID:" | sed "s/^[[:space:]]*SSID: //" | grep -v "^$" | sort -u
        elif command -v wpa_cli >/dev/null 2>&1; then
            wpa_cli -i wlan0 scan >/dev/null
            sleep 2
            wpa_cli -i wlan0 scan_results
        else
            echo "Użyj: wifi connect <NAZWA_SIECI> [HASLO]"
        fi
        ;;
    connect)
        SSID="${2:-}"
        PSK="${3:-}"
        if [ -z "$SSID" ]; then
            echo "Użycie: wifi connect <NAZWA_SIECI> [HASLO]"
            exit 1
        fi
        mkdir -p /etc /var/run
        if [ -n "$PSK" ]; then
            cat << CONF > /etc/wpa_supplicant.conf
ctrl_interface=/var/run/wpa_supplicant
ap_scan=1
update_config=1

network={
    ssid="$SSID"
    psk="$PSK"
    key_mgmt=WPA-PSK
}
CONF
        else
            cat << CONF > /etc/wpa_supplicant.conf
ctrl_interface=/var/run/wpa_supplicant
ap_scan=1
update_config=1

network={
    ssid="$SSID"
    key_mgmt=NONE
}
CONF
        fi
        killall wpa_supplicant 2>/dev/null || true
        if [ -x /usr/sbin/wpa_supplicant ]; then
            wpa_supplicant -B -i wlan0 -c /etc/wpa_supplicant.conf
            sleep 3
        fi
        udhcpc -i wlan0 -s /usr/share/udhcpc/default.script
        ;;
    auto)
        # 1) Odczyt konfiguracji użytkownika z partycji /boot/macromag-wifi.txt (FAT32 - łatwe do edycji na Windows/Mac/Linux)
        mkdir -p /boot
        mount /dev/mmcblk0p1 /boot 2>/dev/null || true
        if [ -f /boot/macromag-wifi.txt ]; then
            . /boot/macromag-wifi.txt
            if [ -n "${WIFI_SSID:-}" ]; then
                /usr/bin/wifi connect "$WIFI_SSID" "${WIFI_PSK:-}"
                exit 0
            fi
        fi
        # 2) Jeśli użytkownik zapisał wcześniej sieć komendą `wifi connect`, połącz automatycznie
        if [ -f /etc/wpa_supplicant.conf ]; then
            killall wpa_supplicant 2>/dev/null || true
            if [ -x /usr/sbin/wpa_supplicant ]; then
                wpa_supplicant -B -i wlan0 -c /etc/wpa_supplicant.conf
                sleep 3
            fi
            udhcpc -i wlan0 -s /usr/share/udhcpc/default.script
        fi
        ;;
    status)
        ip addr show wlan0
        ;;
    *)
        echo "MacroMag Wi-Fi Manager"
        echo "  wifi scan                    - wyszukaj dostępne sieci Wi-Fi"
        echo "  wifi connect <SSID> [HASLO]  - połącz z dowolną siecią (z hasłem lub otwartą) i zapisz"
        echo "  wifi auto                    - połącz automatycznie z zapisaną siecią lub /boot/macromag-wifi.txt"
        echo "  wifi status                  - pokaż adres IP i stan połączenia"
        ;;
esac
WIFI
chmod +x "$ROOTFS_DIR/usr/bin/wifi"

FW_BASE="https://github.com/raspberrypi/firmware/raw/master/boot"
for file in bootcode.bin start.elf fixup.dat kernel.img bcm2708-rpi-zero-w.dtb; do
    curl -sL "$FW_BASE/$file" -o "$BOOT_DIR/$file"
done

KERNEL_VER=$(strings "$BOOT_DIR/kernel.img" | grep -oE "6\.[0-9]+\.[0-9]+\+" | head -n1 || true)
if [ -n "$KERNEL_VER" ]; then
    curl -sL "https://github.com/raspberrypi/firmware/archive/refs/heads/master.tar.gz" |         tar -xz --strip-components=2 -C "$ROOTFS_DIR/lib" "firmware-master/modules/$KERNEL_VER" 2>/dev/null || true
fi

cat << "CFG" > "$BOOT_DIR/config.txt"
kernel=kernel.img
enable_uart=1
hdmi_force_hotplug=1
gpu_mem=16
dtoverlay=disable-bt
CFG

cat << "CMD" > "$BOOT_DIR/cmdline.txt"
console=serial0,115200 console=tty1 root=/dev/mmcblk0p2 rootfstype=ext4 fsck.repair=yes rootwait init=/init
CMD

cat << "WIFITXT" > "$BOOT_DIR/macromag-wifi.txt"
# Opcjonalna autokonfiguracja Wi-Fi dla MacroMag OS (partycja BOOT widoczna w Windows/Linux/macOS)
# Wpisz nazwę sieci i hasło poniżej, aby system połączył się automatycznie przy starcie:
WIFI_SSID=""
WIFI_PSK=""
WIFITXT

dd if=/dev/zero of="$IMG_NAME" bs=1M count="$IMG_SIZE_MB" status=none

parted -s "$IMG_NAME" mklabel msdos
parted -s "$IMG_NAME" mkpart primary fat32 1MiB "${BOOT_SIZE_MB}MiB"
parted -s "$IMG_NAME" set 1 boot on
parted -s "$IMG_NAME" mkpart primary ext4 "${BOOT_SIZE_MB}MiB" 100%

LOOP_DEV=$(sudo losetup --find --show --partscan "$IMG_NAME")
trap "sudo umount "$BUILD_DIR/mnt_boot" "$BUILD_DIR/mnt_root" 2>/dev/null || true; sudo losetup -d "$LOOP_DEV" 2>/dev/null || true" EXIT

sudo mkfs.vfat -F 32 -n "MACROMAG_BOOT" "${LOOP_DEV}p1" >/dev/null
sudo mkfs.ext4 -F -L "MACROMAG_ROOT" "${LOOP_DEV}p2" >/dev/null

mkdir -p "$BUILD_DIR/mnt_boot" "$BUILD_DIR/mnt_root"
sudo mount "${LOOP_DEV}p1" "$BUILD_DIR/mnt_boot"
sudo mount "${LOOP_DEV}p2" "$BUILD_DIR/mnt_root"

sudo cp -r "$BOOT_DIR"/* "$BUILD_DIR/mnt_boot/"
sudo cp -a "$ROOTFS_DIR"/* "$BUILD_DIR/mnt_root/"

sync
sudo umount "$BUILD_DIR/mnt_boot" "$BUILD_DIR/mnt_root"
sudo losetup -d "$LOOP_DEV"
trap - EXIT
