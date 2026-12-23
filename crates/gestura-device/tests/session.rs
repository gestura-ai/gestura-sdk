//! What a session puts on the wire.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use gestura_device::{
    Characteristic, DeviceLink, DeviceSession, LinkError, NotifyFn, ProfileRegistry,
};
use gestura_protocol::SemanticHapticPattern;

/// Remembers haptic writes, and lets other tasks in between two of them.
struct Recorder {
    max_write: usize,
    writes: Mutex<Vec<Vec<u8>>>,
}

#[async_trait]
impl DeviceLink for Recorder {
    fn has(&self, characteristic: Characteristic) -> bool {
        characteristic == Characteristic::HapticCommand
    }
    fn max_write(&self) -> usize {
        self.max_write
    }
    async fn read(&self, _: Characteristic) -> Result<Vec<u8>, LinkError> {
        Err(LinkError::Disconnected)
    }
    async fn write(&self, _: Characteristic, bytes: &[u8]) -> Result<(), LinkError> {
        self.writes.lock().unwrap().push(bytes.to_vec());
        tokio::task::yield_now().await;
        Ok(())
    }
    async fn subscribe(&self, _: Characteristic, _: NotifyFn) -> Result<(), LinkError> {
        Ok(())
    }
    async fn unsubscribe(&self, _: Characteristic) -> Result<(), LinkError> {
        Ok(())
    }
    async fn disconnect(&self) {}
}

#[tokio::test]
async fn long_commands_go_in_pieces_that_never_mix() {
    let waveform = |fill: char| SemanticHapticPattern::Waveform {
        data: fill.to_string().repeat(2732),
        sample_rate_hz: 8000,
        intensity: 1.0,
    };
    // The largest answer a link may give is still capped at Bluetooth's limit.
    for (max_write, size) in [(244, 244), (495, 495), (4000, 512)] {
        let link = Arc::new(Recorder {
            max_write,
            writes: Mutex::default(),
        });
        let session =
            DeviceSession::open(link.clone(), &ProfileRegistry::builtin(), Arc::new(|_| {}))
                .await
                .unwrap();
        let (a, b) = tokio::join!(session.haptic(waveform('A')), session.haptic(waveform('B')));
        assert_eq!((a.unwrap(), b.unwrap()), (1, 2));

        let writes = link.writes.lock().unwrap();
        assert!(writes.iter().all(|w| w.len() <= size));
        // The ring knows a new command by how it begins.
        let starts: Vec<_> = (0..writes.len())
            .filter(|&i| writes[i].starts_with(b"{\"protocol_version\""))
            .collect();
        assert_eq!(starts, [0, writes.len() / 2]);
        for (command, fill) in writes.chunks(writes.len() / 2).zip(["AAAA", "BBBB"]) {
            let json: serde_json::Value = serde_json::from_slice(&command.concat()).unwrap();
            assert!(json.to_string().contains(fill));
        }
    }
}
