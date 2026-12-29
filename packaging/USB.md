# Glisse — USB

**Français** — Utilisez Glisse sans privilèges, depuis la session locale
active. Les paquets DEB et RPM fournissent déjà la règle udev. Pour
l’AppImage, si l’accès est refusé, faites placer le fichier vérifié
`70-atk-a9.rules` dans `/etc/udev/rules.d/` (root:root, 0644) par
l’administrateur. Après rechargement des règles, rebranchez la souris ou
le récepteur. La règle cible uniquement l’interface 01 des souris et
récepteurs répertoriés. Mettez aussi à jour toute ancienne copie dans
/etc : elle est prioritaire sur celle du paquet.

**English** — Run Glisse unprivileged from the active local session.
DEB and RPM packages already include the udev rule. For the AppImage,
if access is denied, ask the administrator to place the verified
`70-atk-a9.rules` in `/etc/udev/rules.d/` (root:root, 0644). After
reloading the rules, reconnect the mouse or receiver. The rule only covers
interface 01 on the listed mice and receivers. Update any older copy in
/etc too: it overrides the packaged rule.

**Español** — Ejecuta Glisse sin privilegios desde la sesión local activa.
Los paquetes DEB y RPM ya incluyen la regla udev. Si se deniega el acceso
con la AppImage, pide al administrador que coloque el archivo verificado
`70-atk-a9.rules` en `/etc/udev/rules.d/` (root:root, 0644). Tras recargar
las reglas, vuelve a conectar el ratón o el receptor. La regla solo se
aplica a la interfaz 01 de los ratones y receptores indicados. Actualiza
también cualquier copia en /etc: tiene prioridad sobre la del paquete.
