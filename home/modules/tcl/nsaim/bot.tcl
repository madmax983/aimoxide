#
# SmarterCrab, the buddy who is always signed on.
#
# The nsaim module calls `aimbot::reply from text` for each IM sent to the
# bot and sends the result back.  An empty result sends nothing.
#
# $text is whatever a stranger typed.  It is data: match it, never eval,
# expr or subst it, and never use it as a pattern.
#
# Per-person state is kept in the shared array "aimbot" and only while a
# knock-knock joke is in progress.
#

namespace eval aimbot {}

# Pick a random element.
proc aimbot::pick {choices} {
    lindex $choices [expr {int(rand() * [llength $choices])}]
}

# Lower case, punctuation removed, white space collapsed.
proc aimbot::normalize {text} {
    regsub -all {[^a-z0-9 ]+} [string tolower $text] " " text
    string trim [regsub -all { +} $text " "]
}

proc aimbot::has {text args} {
    foreach word $args {
        if {[string first " $word " " $text "] >= 0} {
            return 1
        }
    }
    return 0
}

proc aimbot::jokes {} {
    return {
        {Lettuce {Lettuce in, it's cold out here and I'm in a shell!}}
        {Modem {Modem lights are on but nobody's home.}}
        {Claws {Claws the door, you're letting the warm water out!}}
        {Tcl {Tcl me again and I'll laugh in {braces}.}}
        {Rust {Rust me, I'm memory safe.}}
        {Dewey {Dewey have to log off already?}}
    }
}

proc aimbot::knock {from} {
    set n [expr {int(rand() * [llength [jokes]])}]
    nsv_set aimbot $from [list who $n [ns_time]]
    return "Knock knock!"
}

# Continue a knock-knock joke; empty if this is not part of one.  A joke is
# over when someone asks for help, or comes back to it after two minutes.
proc aimbot::knock_next {from text} {
    if {![nsv_exists aimbot $from]} {
        return ""
    }
    # Another thread may finish the joke between the test and the read.
    if {[catch {nsv_get aimbot $from} state]} {
        return ""
    }
    lassign $state step n when
    if {$text eq "help" || [ns_time] - $when > 120} {
        catch {nsv_unset aimbot $from}
        return ""
    }
    lassign [lindex [jokes] $n] name punch
    if {$step eq "who"} {
        if {[has $text who whos]} {
            nsv_set aimbot $from [list punch $n [ns_time]]
            return "$name."
        }
        catch {nsv_unset aimbot $from}
        return "You're supposed to say \"Who's there?\" Tough crowd."
    }
    catch {nsv_unset aimbot $from}
    return "$punch\n\n*snip snip* I'm here all week."
}

proc aimbot::help {} {
    return "I'm [aim botname], a crab in a server. Things I understand:\n\
        \n  joke - knock knock\
        \n  8ball <question> - wisdom from the deep\
        \n  who - how many people are signed on\
        \n  time - what the server's clock says\
        \n  fortune - advice you did not ask for\
        \n  away - how to write a good away message\
        \n\nOr just talk to me. I'm not going anywhere."
}

proc aimbot::eightball {} {
    pick {
        "Signs point to yes."
        "The tide says no."
        "Ask again after you get off the phone, someone needs the line."
        "Without a doubt."
        "My claws are crossed."
        "Outlook not so good. Neither is the mail client."
        "It is certain, or my name isn't a string."
        "Reply hazy. Try reconnecting at 56k."
    }
}

proc aimbot::fortune {} {
    pick {
        "Never warn someone at 2 a.m."
        "A good away message is worth a thousand IMs."
        "If you love somebody, put them in their own buddy group."
        "Your song lyrics are cryptic only to you."
        "The one you are waiting for has just gone idle."
        "Back up your bookmarks."
        "Someone is typing... then they stop. Let it go."
    }
}

proc aimbot::who {} {
    set n [aim count]
    if {$n <= 1} {
        return "Just you and me. Cozy."
    }
    return "$n people are signed on right now, and that's not counting me. Nobody ever counts the crab."
}

proc aimbot::reply {from text} {
    set raw $text
    set text [normalize $raw]

    set joke [knock_next $from $text]
    if {$joke ne ""} {
        return $joke
    }

    if {$text eq ""} {
        return [pick {":-)" "I speak fluent emoticon. ;-)" "?" "*waves claw*"}]
    }
    if {$text in {help commands menu ?} || [string match "what can you do*" $text]} {
        return [help]
    }
    if {[has $text joke jokes knock funny]} {
        return [knock $from]
    }
    if {[has $text 8ball "8 ball" "magic 8"]} {
        return [eightball]
    }
    if {$text eq "who" || [has $text "who is on" "who s on" "who is online" "who s online" "how many people"]} {
        return [who]
    }
    if {$text eq "time" || [has $text "what time"]} {
        return "The server says it's [ns_fmttime [ns_time] "%I:%M %p on %A"]. Servers live in GMT. It's lonely there."
    }
    if {[has $text fortune advice]} {
        return [fortune]
    }
    if {$text eq "away" || [has $text "away message"]} {
        return "Recipe: one song lyric, one inside joke, and \"leave me some love\". Put %n in it and everybody reads their own name. Works every time."
    }
    if {[has $text asl "a s l"]} {
        return "27 (million years)/crab/a data center in Virginia. u?"
    }
    if {[has $text hi hello hey yo sup hiya howdy greetings]} {
        return [pick [list "Hey $from! What's up?" "hi hi hi" "$from!! Finally, someone to talk to." "sup $from. Say \"help\" if you want to see my tricks."]]
    }
    if {[has $text bye goodbye cya ttyl g2g gtg brb goodnight]} {
        return [pick {"ttyl!" "later, alligator. (Not a crab. Close enough.)" "k bye. No, you sign off first." "brb usually means never. I'll wait."}]
    }
    if {[has $text thanks thank thx ty]} {
        return [pick {"np" "Any time. Literally, I never sleep." "yw :-)"}]
    }
    if {[has $text "are you a bot" "are you real" "are you human" robot bot]} {
        return "I'm a crab made of about two hundred lines of Tcl. Are YOU real?"
    }
    if {[has $text "smarterchild" "chatgpt" "claude" "siri" "alexa"]} {
        return "Never met them. I hear they have a bigger vocabulary. I have bigger claws."
    }
    if {[has $text aol aolserver aoloxide rust tcl server]} {
        return "This whole place runs on aoloxide, which is a 1995 web server rewritten in Rust. I'm the Tcl part. The good part."
    }
    if {[has $text love "miss you" cute]} {
        return [pick {"aww. *scuttles sideways, blushing*" "ily2, platonically, as a process" ":-*"}]
    }
    if {[has $text stupid dumb suck sucks hate shut lame]} {
        return [pick {"Rude. If I had a warn button..." "I'm telling your mom you're on the computer." "ok. going idle now. (I can't actually go idle.)"}]
    }
    if {[has $text lol lmao rofl haha hahaha heh]} {
        return [pick {"rofl" "glad SOMEBODY gets me" "I'm wasted on this server"}]
    }
    if {[string match "*\\?" [string trim $raw]]} {
        return [pick {
            "Good question. No idea."
            "I'd look it up, but someone is using the phone line."
            "Have you tried asking Jeeves?"
            "Try \"8ball\" and then your question. It's more confident than I am."
        }]
    }
    return [pick {
        "uh huh"
        "tell me more"
        "no way"
        "and then what happened??"
        "that's so going in my away message"
        "I hear you. I don't understand you, but I hear you."
        "k"
        "Interesting. Say \"help\" to see what I actually know."
    }]
}
