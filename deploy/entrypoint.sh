#!/bin/sh
# A Fly volume is mounted owned by root: give it to the service user, then
# drop privileges for good.
set -eu
if [ "$(id -u)" = 0 ]; then
    chown -R aim:aim "$AIMOXIDE_DATA"
    exec setpriv --reuid=aim --regid=aim --clear-groups --no-new-privs "$0" "$@"
fi
# nscp wants a crypt(3) hash; people want to set a password.
if [ -n "${AIMOXIDE_ADMIN_PASSWORD:-}" ]; then
    AIMOXIDE_ADMIN="admin:$(perl -e 'print crypt($ENV{AIMOXIDE_ADMIN_PASSWORD}, "ax")')"
    export AIMOXIDE_ADMIN
    unset AIMOXIDE_ADMIN_PASSWORD
fi
exec aimoxide -t /app/nsconfig.tcl "$@"
