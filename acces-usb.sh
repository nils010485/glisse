#!/bin/sh
set -eu
cd "$(dirname "$0")"
sudo install -m 0644 70-atk-a9.rules /etc/udev/rules.d/70-atk-a9.rules
sudo udevadm control --reload-rules
for vendor in 3554 373b; do
    sudo udevadm trigger --action=add --subsystem-match=hidraw --property-match=ID_VENDOR_ID="$vendor" --settle
done
echo "Accès USB installé. Si nécessaire, rebranchez la souris et le récepteur."
