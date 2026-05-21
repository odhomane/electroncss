use std::collections::HashMap;
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub enum PortEvent {
    Opened(u16),
    Closed(u16),
}

/// Check if a TCP port is open/listening using lsof.
pub fn is_port_open(port: u16) -> bool {
    let output = Command::new("lsof")
        .args(["-i", &format!(":{}", port), "-sTCP:LISTEN", "-n", "-P"])
        .output();
    match output {
        Ok(out) => !out.stdout.is_empty(),
        Err(_) => false,
    }
}

/// Polls a set of ports for open/close transitions.
/// Accepts a pluggable check function so it's testable without lsof.
pub struct PortWatcher<F = fn(u16) -> bool>
where
    F: Fn(u16) -> bool,
{
    ports: Vec<u16>,
    state: HashMap<u16, bool>,
    check: F,
}

impl PortWatcher<fn(u16) -> bool> {
    pub fn new(ports: Vec<u16>) -> Self {
        Self {
            ports,
            state: HashMap::new(),
            check: is_port_open,
        }
    }
}

impl<F: Fn(u16) -> bool> PortWatcher<F> {
    pub fn with_checker(ports: Vec<u16>, check: F) -> Self {
        Self {
            ports,
            state: HashMap::new(),
            check,
        }
    }

    /// Returns events since the last poll. Call on a 2-second interval.
    pub fn poll(&mut self) -> Vec<PortEvent> {
        let mut events = vec![];
        for &port in &self.ports {
            let open = (self.check)(port);
            let was_open = *self.state.get(&port).unwrap_or(&false);
            if open && !was_open {
                events.push(PortEvent::Opened(port));
            } else if !open && was_open {
                events.push(PortEvent::Closed(port));
            }
            self.state.insert(port, open);
        }
        events
    }

    /// Replace the watched port list (e.g. after config change).
    pub fn update_ports(&mut self, ports: Vec<u16>) {
        self.state.retain(|p, _| ports.contains(p));
        self.ports = ports;
    }

    pub fn ports_snapshot(&self) -> &[u16] {
        &self.ports
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_port_opened_event() {
        let open_ports: Arc<Mutex<Vec<u16>>> = Arc::new(Mutex::new(vec![]));
        let ports_clone = Arc::clone(&open_ports);
        let check = move |port: u16| ports_clone.lock().unwrap().contains(&port);

        let mut watcher = PortWatcher::with_checker(vec![9222], check);

        // Nothing open yet — no events
        let events = watcher.poll();
        assert!(events.is_empty());

        // Port opens
        open_ports.lock().unwrap().push(9222);
        let events = watcher.poll();
        assert_eq!(events, vec![PortEvent::Opened(9222)]);

        // Still open — no new events
        let events = watcher.poll();
        assert!(events.is_empty());
    }

    #[test]
    fn test_port_closed_event() {
        let open_ports: Arc<Mutex<Vec<u16>>> = Arc::new(Mutex::new(vec![9222]));
        let ports_clone = Arc::clone(&open_ports);
        let check = move |port: u16| ports_clone.lock().unwrap().contains(&port);

        let mut watcher = PortWatcher::with_checker(vec![9222], check);

        // First poll sees it as newly opened
        let events = watcher.poll();
        assert_eq!(events, vec![PortEvent::Opened(9222)]);

        // Port closes
        open_ports.lock().unwrap().retain(|&p| p != 9222);
        let events = watcher.poll();
        assert_eq!(events, vec![PortEvent::Closed(9222)]);
    }

    #[test]
    fn test_update_ports() {
        let check = |_: u16| false;
        let mut watcher = PortWatcher::with_checker(vec![9222, 9333], check);
        watcher.poll(); // seed state

        watcher.update_ports(vec![9444]);
        assert_eq!(watcher.ports, vec![9444]);
        // Old state removed
        assert!(!watcher.state.contains_key(&9222));
    }
}
