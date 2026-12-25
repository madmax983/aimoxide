<%
  # The counter starts over with the server, as counters always did.
  set hits [nsv_incr aimabout hits]
  set digits [format %06d $hits]
  array set stats [aim stats]
  set up [expr {$stats(uptime) / 3600}]
%><!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>~*~ about aimoxide ~*~</title>
<link rel="stylesheet" href="/css/about.css">
</head>
<body>
<main>
<h1><span aria-hidden="true">~*~</span> Welcome to the aimoxide home page <span aria-hidden="true">~*~</span></h1>
<p class="construction">UNDER CONSTRUCTION <span aria-hidden="true">/!\</span> SINCE 1999 <span aria-hidden="true">/!\</span> UNDER CONSTRUCTION</p>

<p>aimoxide is an instant messenger the way they used to be: a buddy list, a door that creaks,
and away messages nobody asked for. It runs on
<a href="https://github.com/madmax983/aoloxide">aoloxide</a>, a port of the AOLserver web server to Rust.</p>

<table>
<caption>LIVE STATS!!! (reload for more)</caption>
<tr><th scope="row">People signed on</th><td><%= $stats(online) %></td></tr>
<tr><th scope="row">Most at once</th><td><%= $stats(peak) %></td></tr>
<tr><th scope="row">Screen names</th><td><%= $stats(accounts) %></td></tr>
<tr><th scope="row">IMs since the last reboot</th><td><%= $stats(ims) %></td></tr>
<tr><th scope="row">Hours without a reboot</th><td><%= $up %></td></tr>
</table>

<h2>What we keep</h2>
<p>Your screen name, a hash of your password, your profile, your buddy list and who you blocked.
Instant messages pass through the server's memory and are never written down.
You can delete your screen name, and all of it, under Preferences.</p>

<p>You are visitor number</p>
<p class="counter" aria-label="<%= $hits %>"><%
  foreach d [split $digits ""] { ns_adp_puts -nonewline "<span aria-hidden=\"true\">$d</span>" }
%></p>

<p class="small">Best viewed with your eyes at 800x600. Page made by hand on
<%= [ns_info name] %>/<%= [ns_info version] %>.</p>
<p><a href="/">[ Back to the desktop ]</a></p>
<p class="small">aimoxide is a fan project. It is not affiliated with or endorsed by AOL or Yahoo.</p>
</main>
</body>
</html>
