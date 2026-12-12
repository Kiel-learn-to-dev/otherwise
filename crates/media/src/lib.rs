#![forbid(unsafe_code)]

const DEFAULT_QUOTA_BYTES: usize = 32 * 1024 * 1024;
const MAX_SOURCE_BUFFERS: usize = 4;
const MAX_BOXES: usize = 4096;
const MAX_AV_DRIFT_MS: i64 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaError {
    InvalidBox,
    InvalidMime,
    InvalidState,
    InvalidRange,
    QuotaExceeded,
    NotSupported,
    LimitExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoxHeader {
    pub kind: [u8; 4],
    pub offset: usize,
    pub total_size: usize,
    pub header_size: usize,
}

/// Parses ISO BMFF / fMP4 top-level boxes with strict overflow and bounds checks.
pub fn parse_boxes(data: &[u8]) -> Result<Vec<BoxHeader>, MediaError> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < data.len() {
        if out.len() >= MAX_BOXES {
            return Err(MediaError::LimitExceeded);
        }
        let header = data.get(offset..offset + 8).ok_or(MediaError::InvalidBox)?;
        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let kind = [header[4], header[5], header[6], header[7]];
        let (total_size, header_size) = if size32 == 1 {
            let ext = data
                .get(offset + 8..offset + 16)
                .ok_or(MediaError::InvalidBox)?;
            let size64 = u64::from_be_bytes(ext.try_into().map_err(|_| MediaError::InvalidBox)?);
            let total = usize::try_from(size64).map_err(|_| MediaError::InvalidBox)?;
            if total < 16 {
                return Err(MediaError::InvalidBox);
            }
            (total, 16)
        } else if size32 == 0 {
            (data.len() - offset, 8)
        } else {
            let total = size32 as usize;
            if total < 8 {
                return Err(MediaError::InvalidBox);
            }
            (total, 8)
        };
        let end = offset
            .checked_add(total_size)
            .filter(|&e| e <= data.len())
            .ok_or(MediaError::InvalidBox)?;
        out.push(BoxHeader {
            kind,
            offset,
            total_size,
            header_size,
        });
        offset = end;
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeRanges {
    ranges: Vec<TimeRange>,
}

impl TimeRanges {
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn get(&self, idx: usize) -> Option<TimeRange> {
        self.ranges.get(idx).copied()
    }

    pub fn as_slice(&self) -> &[TimeRange] {
        &self.ranges
    }

    pub fn insert(&mut self, start_ms: u64, end_ms: u64) {
        if end_ms <= start_ms {
            return;
        }
        self.ranges.push(TimeRange { start_ms, end_ms });
        self.ranges.sort_by_key(|r| r.start_ms);
        let mut merged: Vec<TimeRange> = Vec::with_capacity(self.ranges.len());
        for r in self.ranges.drain(..) {
            if let Some(last) = merged.last_mut()
                && r.start_ms <= last.end_ms
            {
                last.end_ms = last.end_ms.max(r.end_ms);
                continue;
            }
            merged.push(r);
        }
        self.ranges = merged;
    }

    pub fn contains(&self, pos_ms: u64) -> bool {
        self.ranges
            .iter()
            .any(|r| pos_ms >= r.start_ms && pos_ms < r.end_ms)
    }

    pub fn contiguous_end_from(&self, pos_ms: u64) -> Option<u64> {
        self.ranges
            .iter()
            .find(|r| pos_ms >= r.start_ms && pos_ms < r.end_ms)
            .map(|r| r.end_ms)
    }
}

#[derive(Debug, Clone)]
struct Segment {
    start_ms: u64,
    end_ms: u64,
    bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct SourceBuffer {
    pub mime: String,
    pub has_audio: bool,
    pub has_video: bool,
    max_bytes: usize,
    high_water: usize,
    low_water: usize,
    used_bytes: usize,
    updating: bool,
    paused_for_backpressure: bool,
    segments: Vec<Segment>,
}

impl SourceBuffer {
    pub fn with_quota(mime: &str, max_bytes: usize) -> Result<Self, MediaError> {
        let lower = mime.trim().to_ascii_lowercase();
        if lower.is_empty() || lower.len() > 256 || !lower.contains('/') {
            return Err(MediaError::InvalidMime);
        }
        let has_audio =
            lower.starts_with("audio/") || lower.contains("mp4a") || lower.contains("opus");
        let has_video = lower.starts_with("video/");
        if !has_audio && !has_video {
            return Err(MediaError::NotSupported);
        }
        if max_bytes == 0 {
            return Err(MediaError::QuotaExceeded);
        }
        Ok(Self {
            mime: lower,
            has_audio,
            has_video,
            max_bytes,
            high_water: max_bytes * 3 / 4,
            low_water: max_bytes / 2,
            used_bytes: 0,
            updating: false,
            paused_for_backpressure: false,
            segments: Vec::new(),
        })
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn needs_pause(&self) -> bool {
        self.paused_for_backpressure
    }

    pub fn updating(&self) -> bool {
        self.updating
    }

    pub fn buffered(&self) -> TimeRanges {
        let mut out = TimeRanges::default();
        for seg in &self.segments {
            out.insert(seg.start_ms, seg.end_ms);
        }
        out
    }

    pub fn append_buffer(
        &mut self,
        start_ms: u64,
        duration_ms: u64,
        bytes: &[u8],
    ) -> Result<(), MediaError> {
        if duration_ms == 0 || bytes.is_empty() {
            return Err(MediaError::InvalidRange);
        }
        let end_ms = start_ms
            .checked_add(duration_ms)
            .ok_or(MediaError::InvalidRange)?;
        let next_used = self
            .used_bytes
            .checked_add(bytes.len())
            .filter(|&n| n <= self.max_bytes)
            .ok_or(MediaError::QuotaExceeded)?;
        self.updating = true;
        self.used_bytes = next_used;
        self.segments.push(Segment {
            start_ms,
            end_ms,
            bytes: bytes.to_vec(),
        });
        self.updating = false;
        if self.used_bytes >= self.high_water {
            self.paused_for_backpressure = true;
        }
        Ok(())
    }

    pub fn remove(&mut self, start_ms: u64, end_ms: u64) -> Result<usize, MediaError> {
        if end_ms <= start_ms {
            return Err(MediaError::InvalidRange);
        }
        let mut freed = 0usize;
        self.segments.retain(|seg| {
            let overlaps = seg.start_ms < end_ms && seg.end_ms > start_ms;
            if overlaps {
                freed += seg.bytes.len();
            }
            !overlaps
        });
        self.used_bytes = self.used_bytes.saturating_sub(freed);
        if self.used_bytes <= self.low_water {
            self.paused_for_backpressure = false;
        }
        Ok(freed)
    }

    pub fn abort(&mut self) {
        self.updating = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyState {
    Closed,
    Open,
    Ended,
}

#[derive(Debug, Clone)]
pub struct MediaSource {
    pub ready_state: ReadyState,
    pub duration_ms: Option<u64>,
    default_quota: usize,
    buffers: Vec<SourceBuffer>,
}

impl Default for MediaSource {
    fn default() -> Self {
        Self::with_quota(DEFAULT_QUOTA_BYTES)
    }
}

impl MediaSource {
    pub fn with_quota(default_quota: usize) -> Self {
        Self {
            ready_state: ReadyState::Open,
            duration_ms: None,
            default_quota,
            buffers: Vec::new(),
        }
    }

    pub fn add_source_buffer(&mut self, mime: &str) -> Result<usize, MediaError> {
        if self.ready_state == ReadyState::Closed {
            return Err(MediaError::InvalidState);
        }
        if self.buffers.len() >= MAX_SOURCE_BUFFERS {
            return Err(MediaError::LimitExceeded);
        }
        let sb = SourceBuffer::with_quota(mime, self.default_quota)?;
        self.buffers.push(sb);
        Ok(self.buffers.len() - 1)
    }

    pub fn buffer(&self, index: usize) -> Option<&SourceBuffer> {
        self.buffers.get(index)
    }

    pub fn buffer_mut(&mut self, index: usize) -> Option<&mut SourceBuffer> {
        self.buffers.get_mut(index)
    }

    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    pub fn end_of_stream(&mut self) -> Result<(), MediaError> {
        if self.ready_state != ReadyState::Open {
            return Err(MediaError::InvalidState);
        }
        self.ready_state = ReadyState::Ended;
        let max_end = self
            .buffers
            .iter()
            .filter_map(|sb| sb.buffered().as_slice().last().map(|r| r.end_ms))
            .max();
        if self.duration_ms.is_none() {
            self.duration_ms = max_end;
        }
        Ok(())
    }

    pub fn buffered(&self) -> TimeRanges {
        let mut combined = TimeRanges::default();
        for sb in &self.buffers {
            for r in sb.buffered().as_slice() {
                combined.insert(r.start_ms, r.end_ms);
            }
        }
        combined
    }

    pub fn needs_pause(&self) -> bool {
        self.buffers.iter().any(SourceBuffer::needs_pause)
    }

    pub fn total_bytes(&self) -> usize {
        self.buffers.iter().map(SourceBuffer::used_bytes).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameDecision {
    Present,
    Hold,
    Drop,
    SkippedHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    Ready,
    AudioLost,
    GpuLost,
}

#[derive(Debug, Clone)]
pub struct PlaybackSession {
    pub source: MediaSource,
    pub position_ms: u64,
    pub paused: bool,
    pub ended: bool,
    pub muted: bool,
    pub volume: f32,
    pub video_hidden: bool,
    pub waiting_for_data: bool,
    pub dropped_frames: u64,
    pub presented_frames: u64,
    pub underrun_count: u64,
    pub device_state: DeviceState,
}

impl Default for PlaybackSession {
    fn default() -> Self {
        Self::new(MediaSource::default())
    }
}

impl PlaybackSession {
    pub fn new(source: MediaSource) -> Self {
        Self {
            source,
            position_ms: 0,
            paused: true,
            ended: false,
            muted: false,
            volume: 1.0,
            video_hidden: false,
            waiting_for_data: false,
            dropped_frames: 0,
            presented_frames: 0,
            underrun_count: 0,
            device_state: DeviceState::Ready,
        }
    }

    pub fn is_active(&self) -> bool {
        !self.paused && !self.ended
    }

    pub fn play(&mut self) {
        self.paused = false;
        self.ended = false;
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn seek(&mut self, position_ms: u64) {
        self.position_ms = position_ms;
        self.ended = false;
        self.waiting_for_data = !self.has_buffered_data_at(position_ms);
    }

    pub fn set_video_hidden(&mut self, hidden: bool) {
        self.video_hidden = hidden;
    }

    pub fn notify_audio_device_lost(&mut self) {
        self.device_state = DeviceState::AudioLost;
    }

    pub fn notify_gpu_lost(&mut self) {
        self.device_state = DeviceState::GpuLost;
    }

    pub fn recover_devices(&mut self) {
        self.device_state = DeviceState::Ready;
    }

    fn has_audio_stream(&self) -> bool {
        self.source.buffers.iter().any(|sb| sb.has_audio)
    }

    fn playable_end_at(&self, pos_ms: u64) -> Option<u64> {
        let audio_buffers: Vec<&SourceBuffer> = self
            .source
            .buffers
            .iter()
            .filter(|sb| sb.has_audio)
            .collect();
        if !audio_buffers.is_empty() {
            return audio_buffers
                .iter()
                .filter_map(|sb| sb.buffered().contiguous_end_from(pos_ms))
                .min();
        }
        self.source.buffered().contiguous_end_from(pos_ms)
    }

    fn has_buffered_data_at(&self, pos_ms: u64) -> bool {
        self.playable_end_at(pos_ms).is_some()
    }

    /// Advances playback using the audio clock when an audio track exists.
    pub fn advance(&mut self, elapsed_ms: u64) {
        if self.paused || self.ended || elapsed_ms == 0 {
            return;
        }
        if self.device_state == DeviceState::AudioLost && self.has_audio_stream() {
            // Audio device lost pauses audio clock progression without resetting timeline position.
            self.waiting_for_data = true;
            return;
        }
        let Some(end_ms) = self.playable_end_at(self.position_ms) else {
            if self.source.ready_state == ReadyState::Ended {
                self.ended = true;
                self.waiting_for_data = false;
            } else if !self.waiting_for_data {
                self.waiting_for_data = true;
                self.underrun_count += 1;
            }
            return;
        };
        self.waiting_for_data = false;
        let target = self.position_ms.saturating_add(elapsed_ms);
        if target < end_ms {
            self.position_ms = target;
        } else {
            self.position_ms = end_ms;
            if self.source.ready_state == ReadyState::Ended {
                self.ended = true;
            } else {
                self.waiting_for_data = true;
                self.underrun_count += 1;
            }
        }
    }

    /// Evaluates whether a decoded video frame at `frame_pts_ms` should be presented, held, or dropped.
    pub fn sync_video_frame(&mut self, frame_pts_ms: u64) -> FrameDecision {
        if self.video_hidden || self.device_state == DeviceState::GpuLost {
            return FrameDecision::SkippedHidden;
        }
        let drift = frame_pts_ms as i64 - self.position_ms as i64;
        if drift > 16 {
            FrameDecision::Hold
        } else if drift < -MAX_AV_DRIFT_MS {
            self.dropped_frames += 1;
            FrameDecision::Drop
        } else {
            self.presented_frames += 1;
            FrameDecision::Present
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let len = (8 + payload.len()) as u32;
        let mut out = len.to_be_bytes().to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn fmp4_box_parser_validates_and_rejects_malformed() {
        let mut data = make_box(b"ftyp", b"isom");
        data.extend(make_box(b"moov", &[1, 2, 3, 4]));
        let boxes = parse_boxes(&data).unwrap();
        assert_eq!(boxes.len(), 2);
        assert_eq!(&boxes[0].kind, b"ftyp");
        assert_eq!(boxes[1].total_size, 12);

        // Truncated box
        assert_eq!(
            parse_boxes(&[0, 0, 0, 12, b'm', b'd']),
            Err(MediaError::InvalidBox)
        );
        // Invalid size < 8
        assert_eq!(
            parse_boxes(&[0, 0, 0, 4, b'm', b'd', b'a', b't']),
            Err(MediaError::InvalidBox)
        );
        // Overflowing 64-bit box
        let mut bad64 = vec![0, 0, 0, 1, b'm', b'd', b'a', b't'];
        bad64.extend_from_slice(&u64::MAX.to_be_bytes());
        assert_eq!(parse_boxes(&bad64), Err(MediaError::InvalidBox));
    }

    #[test]
    fn mse_append_remove_abort_quota_and_backpressure() {
        let mut ms = MediaSource::with_quota(100);
        let idx = ms
            .add_source_buffer("audio/mp4; codecs=\"mp4a.40.2\"")
            .unwrap();
        let sb = ms.buffer_mut(idx).unwrap();

        sb.append_buffer(0, 1000, &[1; 50]).unwrap();
        assert!(!sb.needs_pause());
        sb.append_buffer(1000, 1000, &[2; 30]).unwrap();
        assert!(sb.needs_pause()); // 80 >= 75 high_water
        assert_eq!(
            sb.append_buffer(2000, 1000, &[3; 21]),
            Err(MediaError::QuotaExceeded)
        );

        sb.abort();
        assert!(!sb.updating());
        assert_eq!(
            sb.buffered().as_slice(),
            &[TimeRange {
                start_ms: 0,
                end_ms: 2000
            }]
        );

        let freed = sb.remove(0, 1000).unwrap();
        assert_eq!(freed, 50);
        assert_eq!(sb.used_bytes(), 30);
        assert!(!sb.needs_pause()); // 30 <= 50 low_water
    }

    #[test]
    fn audio_clock_av_sync_seek_underrun_hidden_video_and_device_loss() {
        let mut ms = MediaSource::with_quota(4096);
        let audio = ms
            .add_source_buffer("audio/mp4; codecs=\"mp4a.40.2\"")
            .unwrap();
        let video = ms
            .add_source_buffer("video/mp4; codecs=\"avc1.42E01E\"")
            .unwrap();
        ms.buffer_mut(audio)
            .unwrap()
            .append_buffer(0, 5000, &[0xAA; 128])
            .unwrap();
        ms.buffer_mut(video)
            .unwrap()
            .append_buffer(0, 5000, &[0xBB; 256])
            .unwrap();

        let mut session = PlaybackSession::new(ms);
        assert!(!session.is_active());
        session.play();
        assert!(session.is_active());

        session.advance(1000);
        assert_eq!(session.position_ms, 1000);
        assert_eq!(session.sync_video_frame(995), FrameDecision::Present);
        assert_eq!(session.sync_video_frame(1100), FrameDecision::Hold);
        assert_eq!(session.sync_video_frame(850), FrameDecision::Drop);
        assert_eq!(session.dropped_frames, 1);

        // Hiding video skips presentation while audio continues smoothly.
        session.set_video_hidden(true);
        assert_eq!(session.sync_video_frame(1000), FrameDecision::SkippedHidden);
        session.advance(1500);
        assert_eq!(session.position_ms, 2500);

        // GPU loss skips video presentation but keeps audio running.
        session.set_video_hidden(false);
        session.notify_gpu_lost();
        assert_eq!(session.sync_video_frame(2500), FrameDecision::SkippedHidden);
        session.advance(500);
        assert_eq!(session.position_ms, 3000);
        session.recover_devices();
        assert_eq!(session.sync_video_frame(3000), FrameDecision::Present);

        // Audio device loss preserves timeline position until recovered.
        session.notify_audio_device_lost();
        session.advance(500);
        assert_eq!(session.position_ms, 3000);
        session.recover_devices();
        session.advance(500);
        assert_eq!(session.position_ms, 3500);

        // Underrun when advancing past buffered end, then end_of_stream finishes cleanly.
        session.advance(2000);
        assert_eq!(session.position_ms, 5000);
        assert_eq!(session.underrun_count, 1);
        assert!(session.waiting_for_data);

        session.seek(4500);
        session.source.end_of_stream().unwrap();
        session.advance(600);
        assert!(session.ended);
        assert!(!session.is_active());
    }
}
