use core::fmt;

use playdqmj1_sim::{LogEvent, MAX_LOG_EVENTS};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::log_event::{MAX_EVENT_LEN, read_event, write_event};
use crate::sides::{check_viewer, side_of};

pub(crate) const MAX_EVENTS_LEN: usize = 2 + MAX_LOG_EVENTS * MAX_EVENT_LEN;

#[derive(Clone, Copy)]
pub struct Events<'a>(Source<'a>);

#[derive(Clone, Copy)]
enum Source<'a> {
    Log { log: &'a [LogEvent], viewer: u8 },
    Frame(&'a [u8]),
}

impl<'a> Events<'a> {
    pub fn new(log: &'a [LogEvent], viewer: u8) -> Result<Self, ProtoError> {
        let viewer = check_viewer(viewer)?;
        Ok(Self(Source::Log { log, viewer }))
    }

    pub(crate) fn check_viewer(&self, viewer: u8) -> Result<(), ProtoError> {
        let mut owners = self.iter().filter_map(LogEvent::secret_of);
        match owners.find(|&slot| side_of(slot) != viewer) {
            Some(slot) => Err(ProtoError::HiddenEvent { slot }),
            None => Ok(()),
        }
    }

    pub fn iter(&self) -> EventIter<'a> {
        EventIter(match self.0 {
            Source::Log { log, viewer } => Cursor::Log {
                log: log.iter(),
                viewer,
            },
            Source::Frame(bytes) => Cursor::Frame(Reader::new(bytes)),
        })
    }
}

fn is_shown(event: LogEvent, viewer: u8) -> bool {
    event.secret_of().is_none_or(|slot| side_of(slot) == viewer)
}

impl<'a> IntoIterator for &Events<'a> {
    type Item = LogEvent;
    type IntoIter = EventIter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl PartialEq for Events<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Eq for Events<'_> {}

impl fmt::Debug for Events<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self).finish()
    }
}

#[derive(Debug)]
pub struct EventIter<'a>(Cursor<'a>);

#[derive(Debug)]
enum Cursor<'a> {
    Log {
        log: core::slice::Iter<'a, LogEvent>,
        viewer: u8,
    },
    Frame(Reader<'a>),
}

impl Iterator for EventIter<'_> {
    type Item = LogEvent;

    fn next(&mut self) -> Option<LogEvent> {
        match &mut self.0 {
            Cursor::Log { log, viewer } => log.copied().find(|&event| is_shown(event, *viewer)),
            Cursor::Frame(reader) => read_event(reader).ok(),
        }
    }
}

pub(crate) fn write_events(w: &mut Writer<'_>, events: &Events<'_>) -> Result<(), ProtoError> {
    let count = events.iter().count();
    if count > MAX_LOG_EVENTS {
        return Err(event_count_error(count));
    }
    w.write_u16(u16::try_from(count).map_err(|_| event_count_error(count))?)?;
    for event in events {
        write_event(w, event)?;
    }
    Ok(())
}

pub(crate) fn read_events<'a>(r: &mut Reader<'a>) -> Result<Events<'a>, ProtoError> {
    let count = usize::from(r.read_u16()?);
    if count > MAX_LOG_EVENTS {
        return Err(event_count_error(count));
    }
    let tail = r.tail();
    for _ in 0..count {
        read_event(r)?;
    }
    let (bytes, _) = tail.split_at(tail.len() - r.remaining());
    Ok(Events(Source::Frame(bytes)))
}

const fn event_count_error(count: usize) -> ProtoError {
    ProtoError::InvalidEventCount {
        count,
        max: MAX_LOG_EVENTS,
    }
}
