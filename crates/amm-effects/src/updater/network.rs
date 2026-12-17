use std::net::{IpAddr, UdpSocket};

/// The address the machine would use to reach the internet, or `None` when it has no route.
/// UDP connect asks the kernel for a route without sending a packet or resolving a hostname.
/// A change of this value is how the app notices the network coming back.
pub fn network_route() -> Option<IpAddr> {
    [
        ("0.0.0.0:0", "192.0.2.1:443"),
        ("[::]:0", "[2001:db8::1]:443"),
    ]
    .into_iter()
    .find_map(|(local, dest)| {
        let socket = UdpSocket::bind(local).ok()?;
        socket.connect(dest).ok()?;
        Some(socket.local_addr().ok()?.ip())
    })
}
