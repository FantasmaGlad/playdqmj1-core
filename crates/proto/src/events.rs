use core::fmt;

use playdqmj1_sim::{LogEvent, MAX_LOG_EVENTS};

use crate::codec::{Reader, Writer};
use crate::error::ProtoError;
use crate::log_event::{MAX_EVENT_LEN, read_event, write_event};
use crate::shown::ShownEvent;
use crate::sides::check_viewer;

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
        self.iter().try_for_each(|event| event.check_viewer(viewer))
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

impl<'a> IntoIterator for &Events<'a> {
    type Item = ShownEvent;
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
    type Item = ShownEvent;

    fn next(&mut self) -> Option<ShownEvent> {
        match &mut self.0 {
            Cursor::Log { log, viewer } => log.find_map(|&event| ShownEvent::of(event, *viewer)),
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
