use core::fmt;

use playdqmj1_sim::{LogEvent, MAX_LOG_EVENTS};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::log_event::{MAX_EVENT_LEN, read_event, write_event};

pub(crate) const MAX_EVENTS_LEN: usize = 2 + MAX_LOG_EVENTS * MAX_EVENT_LEN;

#[derive(Clone, Copy)]
pub struct Events<'a>(Source<'a>);

#[derive(Clone, Copy)]
enum Source<'a> {
    Log(&'a [LogEvent]),
    Frame(&'a [u8]),
}

impl<'a> Events<'a> {
    pub const fn new(log: &'a [LogEvent]) -> Self {
        Self(Source::Log(log))
    }

    pub fn iter(&self) -> EventIter<'a> {
        EventIter(match self.0 {
            Source::Log(log) => Cursor::Log(log.iter()),
            Source::Frame(bytes) => Cursor::Frame(Reader::new(bytes)),
        })
    }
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
    Log(core::slice::Iter<'a, LogEvent>),
    Frame(Reader<'a>),
}

impl Iterator for EventIter<'_> {
    type Item = LogEvent;

    fn next(&mut self) -> Option<LogEvent> {
        match &mut self.0 {
            Cursor::Log(log) => log.next().copied(),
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
