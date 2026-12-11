use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::io::{BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

/// Minimal Firefox Remote Debugging Protocol (RDP) client used by Ladybird's `--devtools` server.
pub struct RdpClient {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
}

impl RdpClient {
    /// Connect to `127.0.0.1:<port>`, retrying until `timeout` expires.
    pub fn connect_retry(port: u16, timeout: Duration, io_timeout: Duration) -> Result<Self> {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let deadline = Instant::now() + timeout;
        let stream = loop {
            match TcpStream::connect_timeout(&addr, Duration::from_millis(300)) {
                Ok(s) => break s,
                Err(err) => {
                    if Instant::now() >= deadline {
                        return Err(err).context("timed out connecting to Ladybird devtools");
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        };
        Self::from_stream(stream, io_timeout)
    }

    /// Single fast connection attempt to an already-running Ladybird `--devtools` server.
    pub fn connect_once(port: u16, io_timeout: Duration) -> Result<Self> {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        let stream = TcpStream::connect_timeout(&addr, Duration::from_millis(250))
            .with_context(|| format!("could not connect to Ladybird devtools on 127.0.0.1:{port}"))?;
        Self::from_stream(stream, io_timeout)
    }

    fn from_stream(stream: TcpStream, io_timeout: Duration) -> Result<Self> {
        stream.set_read_timeout(Some(io_timeout))?;
        stream.set_write_timeout(Some(io_timeout))?;
        let writer = stream.try_clone()?;
        let mut client = Self {
            reader: BufReader::new(stream),
            writer,
        };
        // Consume initial Firefox RDP root greeting packet.
        let _hello = client.recv_packet()?;
        Ok(client)
    }

    pub fn send_packet(&mut self, value: &Value) -> Result<()> {
        let body = serde_json::to_vec(value)?;
        let header = format!("{}:", body.len());
        self.writer.write_all(header.as_bytes())?;
        self.writer.write_all(&body)?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn recv_packet(&mut self) -> Result<Value> {
        let mut len_bytes = Vec::with_capacity(16);
        let mut byte = [0u8; 1];
        loop {
            self.reader.read_exact(&mut byte)?;
            if byte[0] == b':' {
                break;
            }
            if !byte[0].is_ascii_digit() || len_bytes.len() >= 12 {
                bail!("malformed Firefox RDP packet length prefix");
            }
            len_bytes.push(byte[0]);
        }
        let len_str = std::str::from_utf8(&len_bytes)?;
        let len: usize = len_str.parse()?;
        let mut payload = vec![0u8; len];
        self.reader.read_exact(&mut payload)?;
        let val: Value = serde_json::from_slice(&payload)?;
        Ok(val)
    }

    pub fn recv_until<F>(&mut self, deadline: Instant, mut predicate: F) -> Result<Value>
    where
        F: FnMut(&Value) -> bool,
    {
        while Instant::now() < deadline {
            let pkt = self.recv_packet()?;
            if predicate(&pkt) {
                return Ok(pkt);
            }
        }
        bail!("timed out waiting for expected Ladybird devtools packet")
    }
}
