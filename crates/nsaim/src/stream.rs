//! The task that writes one event stream.

use std::fmt::Write as _;
use std::io;
use std::time::Duration;

use aim_core::Numbered;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::{sleep, timeout};

use crate::live::Stream;

/// How long the client waits before it reconnects.
const RETRY: &str = "retry: 2000\n\n";
/// A comment, which clients ignore and proxies count as traffic.
const HEARTBEAT: &str = ":\n\n";
const HEARTBEAT_EVERY: Duration = Duration::from_secs(15);
/// A client that takes nothing for this long is gone.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the client has to close its side after a `bye`.
const LINGER: Duration = Duration::from_secs(2);

/// Writes the events of `stream` to `socket` until either is over.  `first`
/// is what attaching returned.
pub(crate) async fn run<S>(mut stream: Stream, mut socket: S, first: Vec<Numbered>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    // An error means that the client is gone, which is no news: all there is
    // to do is to drop the stream.
    let said_goodbye = converse(&mut stream, &mut socket, first).await.is_ok();
    // Shutdown waits for this, and not for the client's manners.
    drop(stream);
    if said_goodbye {
        // Closing a socket with unread input resets the connection, which can
        // destroy a `bye` that the client has not read yet.
        let _ = timeout(LINGER, drain(&mut socket)).await;
    }
}

/// Returns when the stream is over, with an error when the client went first.
async fn converse<S>(stream: &mut Stream, socket: &mut S, first: Vec<Numbered>) -> io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    write(socket, RETRY).await?;
    deliver(stream, socket, &first).await?;
    loop {
        let batch = stream.poll();
        deliver(stream, socket, &batch.events).await?;
        if !batch.open {
            return timeout(WRITE_TIMEOUT, socket.shutdown()).await?;
        }
        if batch.events.is_empty() {
            tokio::select! {
                () = stream.woken() => {}
                () = sleep(HEARTBEAT_EVERY) => write(socket, HEARTBEAT).await?,
                () = drain(socket) => return Err(io::ErrorKind::ConnectionAborted.into()),
            }
        }
    }
}

async fn deliver<S>(stream: &mut Stream, socket: &mut S, events: &[Numbered]) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let Some(last) = events.last() else {
        return Ok(());
    };
    write(socket, &encode(stream, events)?).await?;
    stream.wrote(last.id);
    Ok(())
}

fn encode(stream: &Stream, events: &[Numbered]) -> io::Result<String> {
    let mut text = String::new();
    for Numbered { id, event } in events {
        let (id, kind, data) = (stream.event_id(*id), event.kind(), event.data()?);
        // JSON has no raw line breaks, so this is one `data:` line.
        let _ = write!(text, "id: {id}\nevent: {kind}\ndata: {data}\n\n");
    }
    Ok(text)
}

async fn write<S: AsyncWrite + Unpin>(socket: &mut S, text: &str) -> io::Result<()> {
    timeout(WRITE_TIMEOUT, async {
        socket.write_all(text.as_bytes()).await?;
        socket.flush().await
    })
    .await?
}

/// Reads and ignores until the client closes the connection.  It has nothing
/// to say on a stream, but this is how we notice at once that it left.
async fn drain<S: AsyncRead + Unpin>(socket: &mut S) {
    let mut ignored = [0; 256];
    while socket.read(&mut ignored).await.is_ok_and(|n| n > 0) {}
}

#[cfg(test)]
mod tests;
