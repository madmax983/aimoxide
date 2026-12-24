#
# aimoxide configuration.  Everything that differs between a laptop and
# production comes from the environment:
#
#   AIMOXIDE_DATA          directory of the database (default: the home)
#   AIMOXIDE_ADDRESS       address to listen on (127.0.0.1)
#   PORT                   port to listen on (8000)
#   AIMOXIDE_URL           public URL, e.g. https://aimoxide.fly.dev; an https
#                          URL turns on secure cookies and HSTS
#   AIMOXIDE_CLIENT_IP     header that carries the client's address.  Set it only
#                          behind a proxy that overwrites the header.
#   AIMOXIDE_REGISTRATION  open, invite or closed (open)
#   AIMOXIDE_INVITE_CODE   the code for "invite"
#   AIMOXIDE_MOTD          a line shown at sign-on
#   AIMOXIDE_ADMIN         "user:crypt(3)-hash" enables the control port on
#                          127.0.0.1:9999 (see docs/operations.md)
#

proc env_or {name default} {
    global env
    if {[info exists env($name)] && $env($name) ne ""} {
        return $env($name)
    }
    return $default
}

set root    [file normalize [file dirname [ns_info config]]]
set home    $root/home
set data    [env_or AIMOXIDE_DATA $home]
set address [env_or AIMOXIDE_ADDRESS 127.0.0.1]
set port    [env_or PORT 8000]
set url     [string trimright [env_or AIMOXIDE_URL "http://localhost:$port"] /]
set admin   [env_or AIMOXIDE_ADMIN ""]

ns_section "ns/parameters"
    ns_param home $home
    ns_param logdebug false
    ns_param pidfile $data/aimoxide.pid
    ns_param shutdowntimeout 10

ns_section "ns/mimetypes"
    ns_param default "application/octet-stream"
    ns_param .adp "text/html; charset=utf-8"
    ns_param .js "text/javascript; charset=utf-8"
    ns_param .css "text/css; charset=utf-8"
    ns_param .svg "image/svg+xml"

ns_section "ns/servers"
    ns_param aim "aimoxide"

ns_section "ns/server/aim"
    ns_param directoryfile "index.adp"
    ns_param pageroot $home/servers/aim/pages
    # Streams do not hold a thread (ADR 0002), so a few are plenty.
    ns_param minthreads 2
    ns_param maxthreads 10
    ns_param urlcharset "utf-8"
    ns_param outputcharset "utf-8"
    ns_param inputcharset "utf-8"

ns_section "ns/server/aim/adp"
    ns_param map "/*.adp"

ns_section "ns/server/aim/modules"
    ns_param nssock nssock.so
    ns_param nsaim nsaim.so
    if {$admin ne ""} {
        ns_param nscp nscp.so
    }

ns_section "ns/server/aim/module/nssock"
    ns_param address $address
    ns_param hostname localhost
    ns_param port $port
    ns_param location $url
    ns_param maxsock 1000
    ns_param maxinput 131072

ns_section "ns/server/aim/module/nsaim"
    ns_param database $data/aim.db
    ns_param securecookies [string match "https://*" $url]
    ns_param registration [env_or AIMOXIDE_REGISTRATION open]
    foreach {param var} {
        clientipheader AIMOXIDE_CLIENT_IP
        invitecode     AIMOXIDE_INVITE_CODE
        motd           AIMOXIDE_MOTD
    } {
        if {[env_or $var ""] ne ""} {
            ns_param $param $env($var)
        }
    }

if {$admin ne ""} {
    ns_section "ns/server/aim/module/nscp"
        ns_param address 127.0.0.1
        ns_param port 9999
        ns_param echopassword false
        # Off: a broadcast or a reason to kick someone is not for the log.
        ns_param cpcmdlogging false
    ns_section "ns/server/aim/module/nscp/users"
        ns_param user $admin
}
