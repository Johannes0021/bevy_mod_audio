use futures::channel::oneshot;
use rodio::{ChannelCount, Sample, SampleRate, Source, source::SeekError};
use std::{fmt, time::Duration};

//==================================================================================================
// SourceRecoveryError
//==================================================================================================

pub enum SourceRecoveryError {
    Empty(SourceRecovery),
    Canceled {
        error: oneshot::Canceled,
        recovery: SourceRecovery,
    },
}

impl fmt::Debug for SourceRecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceRecoveryError::Empty(_) => f.write_str("Empty"),
            SourceRecoveryError::Canceled { error, recovery: _ } => {
                f.debug_struct("Canceled").field("error", error).finish()
            }
        }
    }
}

//==================================================================================================
// SourceRecovery
//==================================================================================================

pub struct SourceRecovery {
    source_rx: oneshot::Receiver<Box<dyn Source + Send + 'static>>,
}

impl SourceRecovery {
    pub fn recover(mut self) -> Result<Box<dyn Source + Send + 'static>, SourceRecoveryError> {
        match self.source_rx.try_recv() {
            Ok(Some(source)) => Ok(source),
            Ok(None) => Err(SourceRecoveryError::Empty(self)),
            Err(error) => Err(SourceRecoveryError::Canceled {
                error,
                recovery: self,
            }),
        }
    }
}

//==================================================================================================
// RecoverableSource
//==================================================================================================

pub struct RecoverableSource {
    inner: Option<Box<dyn Source + Send + 'static>>,
    source_tx: Option<oneshot::Sender<Box<dyn Source + Send + 'static>>>,
}

impl Drop for RecoverableSource {
    fn drop(&mut self) {
        if let (Some(source_tx), Some(inner)) = (self.source_tx.take(), self.inner.take()) {
            let _ = source_tx.send(inner);
        }
    }
}

impl RecoverableSource {
    pub fn new(source: Box<dyn Source + Send + 'static>) -> (Self, SourceRecovery) {
        let (source_tx, source_rx) = oneshot::channel();
        let this = Self {
            inner: Some(source),
            source_tx: Some(source_tx),
        };
        let recovery = SourceRecovery { source_rx };

        (this, recovery)
    }

    fn inner(&self) -> &dyn Source {
        self.inner.as_ref().expect("Inner should exist until drop")
    }

    fn inner_mut(&mut self) -> &mut dyn Source {
        self.inner.as_mut().expect("Inner should exist until drop")
    }
}

impl Iterator for RecoverableSource {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.inner_mut().next()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner().size_hint()
    }
}

impl Source for RecoverableSource {
    #[inline]
    fn current_span_len(&self) -> Option<usize> {
        self.inner().current_span_len()
    }

    #[inline]
    fn channels(&self) -> ChannelCount {
        self.inner().channels()
    }

    #[inline]
    fn sample_rate(&self) -> SampleRate {
        self.inner().sample_rate()
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.inner().total_duration()
    }

    #[inline]
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.inner_mut().try_seek(pos)
    }
}
