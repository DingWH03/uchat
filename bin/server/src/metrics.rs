//! 轻量 Prometheus 指标（无额外依赖，进程内原子计数，内部管理口 `/metrics` 暴露）。
use once_cell::sync::Lazy;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

const DURATION_BUCKETS_SECS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

pub struct Metrics {
    http_in_flight: AtomicI64,
    http_requests_total: AtomicU64,
    http_status_classes: [AtomicU64; 5],
    http_duration_buckets: [AtomicU64; 11],
    http_duration_seconds_sum_micros: AtomicU64,
    http_duration_count: AtomicU64,

    ws_connections: AtomicI64,
    ws_connections_total: AtomicU64,
    ws_frames_received_total: AtomicU64,
    ws_frames_sent_total: AtomicU64,

    messages_private_total: AtomicU64,
    messages_group_total: AtomicU64,
    message_errors_total: AtomicU64,

    broadcasts_total: AtomicU64,
    broadcast_recipients_total: AtomicU64,
    broadcast_duration_ms_sum: AtomicU64,
    broadcast_duration_count: AtomicU64,

    push_enqueued_total: AtomicU64,
    push_delivered_total: AtomicU64,
    push_failed_total: AtomicU64,
    push_skipped_total: AtomicU64,
    push_suppressed_total: AtomicU64,
    push_outbox_pending: AtomicU64,

    media_upload_bytes_total: AtomicU64,
    media_upload_total: AtomicU64,
    media_upload_rejected_total: AtomicU64,
    media_thumbnails_total: AtomicU64,
    media_cleanup_deleted_total: AtomicU64,
    push_dead_letter_total: AtomicU64,
    archived_messages_total: AtomicU64,
}

pub static METRICS: Lazy<Metrics> = Lazy::new(Metrics::default);

impl Default for Metrics {
    fn default() -> Self {
        Self {
            http_in_flight: AtomicI64::new(0),
            http_requests_total: AtomicU64::new(0),
            http_status_classes: std::array::from_fn(|_| AtomicU64::new(0)),
            http_duration_buckets: std::array::from_fn(|_| AtomicU64::new(0)),
            http_duration_seconds_sum_micros: AtomicU64::new(0),
            http_duration_count: AtomicU64::new(0),
            ws_connections: AtomicI64::new(0),
            ws_connections_total: AtomicU64::new(0),
            ws_frames_received_total: AtomicU64::new(0),
            ws_frames_sent_total: AtomicU64::new(0),
            messages_private_total: AtomicU64::new(0),
            messages_group_total: AtomicU64::new(0),
            message_errors_total: AtomicU64::new(0),
            broadcasts_total: AtomicU64::new(0),
            broadcast_recipients_total: AtomicU64::new(0),
            broadcast_duration_ms_sum: AtomicU64::new(0),
            broadcast_duration_count: AtomicU64::new(0),
            push_enqueued_total: AtomicU64::new(0),
            push_delivered_total: AtomicU64::new(0),
            push_failed_total: AtomicU64::new(0),
            push_skipped_total: AtomicU64::new(0),
            push_suppressed_total: AtomicU64::new(0),
            push_outbox_pending: AtomicU64::new(0),
            media_upload_bytes_total: AtomicU64::new(0),
            media_upload_total: AtomicU64::new(0),
            media_upload_rejected_total: AtomicU64::new(0),
            media_thumbnails_total: AtomicU64::new(0),
            media_cleanup_deleted_total: AtomicU64::new(0),
            push_dead_letter_total: AtomicU64::new(0),
            archived_messages_total: AtomicU64::new(0),
        }
    }
}

impl Metrics {
    pub fn http_request_started(&self) {
        self.http_in_flight.fetch_add(1, Ordering::Relaxed);
        self.http_requests_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn http_request_finished(&self, status: u16, duration_secs: f64) {
        self.http_in_flight.fetch_sub(1, Ordering::Relaxed);
        let class = match status {
            100..=199 => 0,
            200..=299 => 1,
            300..=399 => 2,
            400..=499 => 3,
            _ => 4,
        };
        self.http_status_classes[class].fetch_add(1, Ordering::Relaxed);
        for (idx, bound) in DURATION_BUCKETS_SECS.iter().enumerate() {
            if duration_secs <= *bound {
                self.http_duration_buckets[idx].fetch_add(1, Ordering::Relaxed);
            }
        }
        self.http_duration_seconds_sum_micros
            .fetch_add((duration_secs * 1_000_000.0) as u64, Ordering::Relaxed);
        self.http_duration_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn ws_connected(&self) {
        self.ws_connections.fetch_add(1, Ordering::Relaxed);
        self.ws_connections_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn ws_disconnected(&self) {
        self.ws_connections.fetch_sub(1, Ordering::Relaxed);
    }

    pub fn ws_frame_received(&self) {
        self.ws_frames_received_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn ws_frame_sent(&self) {
        self.ws_frames_sent_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn message_sent(&self, is_group: bool) {
        if is_group {
            self.messages_group_total.fetch_add(1, Ordering::Relaxed);
        } else {
            self.messages_private_total.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn message_error(&self) {
        self.message_errors_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn broadcast(&self, recipients: usize, duration_ms: u64) {
        self.broadcasts_total.fetch_add(1, Ordering::Relaxed);
        self.broadcast_recipients_total
            .fetch_add(recipients as u64, Ordering::Relaxed);
        self.broadcast_duration_ms_sum
            .fetch_add(duration_ms, Ordering::Relaxed);
        self.broadcast_duration_count
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn push_enqueued(&self, count: usize) {
        self.push_enqueued_total
            .fetch_add(count as u64, Ordering::Relaxed);
    }

    pub fn push_delivered(&self) {
        self.push_delivered_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn push_failed(&self) {
        self.push_failed_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn push_skipped(&self) {
        self.push_skipped_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn push_suppressed(&self) {
        self.push_suppressed_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_push_outbox_pending(&self, count: u64) {
        self.push_outbox_pending.store(count, Ordering::Relaxed);
    }

    pub fn media_uploaded(&self, bytes: usize) {
        self.media_upload_total.fetch_add(1, Ordering::Relaxed);
        self.media_upload_bytes_total
            .fetch_add(bytes as u64, Ordering::Relaxed);
    }

    pub fn media_rejected(&self) {
        self.media_upload_rejected_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn media_thumbnail_generated(&self) {
        self.media_thumbnails_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn media_cleanup_deleted(&self, count: usize) {
        self.media_cleanup_deleted_total
            .fetch_add(count as u64, Ordering::Relaxed);
    }

    pub fn push_dead_lettered(&self) {
        self.push_dead_letter_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn messages_archived(&self, count: u64) {
        self.archived_messages_total
            .fetch_add(count, Ordering::Relaxed);
    }

    pub fn render_prometheus(&self) -> String {
        let mut out = String::with_capacity(4096);
        let _ = writeln!(out, "# HELP uchat_http_requests_total Total HTTP requests.");
        let _ = writeln!(out, "# TYPE uchat_http_requests_total counter");
        let _ = writeln!(
            out,
            "uchat_http_requests_total {}",
            self.http_requests_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_http_in_flight gauge");
        let _ = writeln!(
            out,
            "uchat_http_in_flight {}",
            self.http_in_flight.load(Ordering::Relaxed).max(0)
        );
        let _ = writeln!(out, "# TYPE uchat_http_responses_total counter");
        for (idx, label) in ["1xx", "2xx", "3xx", "4xx", "5xx"].iter().enumerate() {
            let _ = writeln!(
                out,
                "uchat_http_responses_total{{status=\"{label}\"}} {}",
                self.http_status_classes[idx].load(Ordering::Relaxed)
            );
        }
        let _ = writeln!(out, "# TYPE uchat_http_request_duration_seconds histogram");
        for (idx, bound) in DURATION_BUCKETS_SECS.iter().enumerate() {
            let _ = writeln!(
                out,
                "uchat_http_request_duration_seconds_bucket{{le=\"{bound}\"}} {}",
                self.http_duration_buckets[idx].load(Ordering::Relaxed)
            );
        }
        let count = self.http_duration_count.load(Ordering::Relaxed);
        let _ = writeln!(
            out,
            "uchat_http_request_duration_seconds_bucket{{le=\"+Inf\"}} {count}"
        );
        let _ = writeln!(
            out,
            "uchat_http_request_duration_seconds_sum {}",
            self.http_duration_seconds_sum_micros
                .load(Ordering::Relaxed) as f64
                / 1_000_000.0
        );
        let _ = writeln!(out, "uchat_http_request_duration_seconds_count {count}");

        let _ = writeln!(out, "# TYPE uchat_ws_connections gauge");
        let _ = writeln!(
            out,
            "uchat_ws_connections {}",
            self.ws_connections.load(Ordering::Relaxed).max(0)
        );
        let _ = writeln!(out, "# TYPE uchat_ws_connections_total counter");
        let _ = writeln!(
            out,
            "uchat_ws_connections_total {}",
            self.ws_connections_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_ws_frames_received_total counter");
        let _ = writeln!(
            out,
            "uchat_ws_frames_received_total {}",
            self.ws_frames_received_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_ws_frames_sent_total counter");
        let _ = writeln!(
            out,
            "uchat_ws_frames_sent_total {}",
            self.ws_frames_sent_total.load(Ordering::Relaxed)
        );

        let _ = writeln!(out, "# TYPE uchat_messages_total counter");
        let _ = writeln!(
            out,
            "uchat_messages_total{{scope=\"private\"}} {}",
            self.messages_private_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "uchat_messages_total{{scope=\"group\"}} {}",
            self.messages_group_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_message_errors_total counter");
        let _ = writeln!(
            out,
            "uchat_message_errors_total {}",
            self.message_errors_total.load(Ordering::Relaxed)
        );

        let _ = writeln!(out, "# TYPE uchat_broadcasts_total counter");
        let _ = writeln!(
            out,
            "uchat_broadcasts_total {}",
            self.broadcasts_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_broadcast_recipients_total counter");
        let _ = writeln!(
            out,
            "uchat_broadcast_recipients_total {}",
            self.broadcast_recipients_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_broadcast_duration_ms_sum counter");
        let _ = writeln!(
            out,
            "uchat_broadcast_duration_ms_sum {}",
            self.broadcast_duration_ms_sum.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_broadcast_duration_count counter");
        let _ = writeln!(
            out,
            "uchat_broadcast_duration_count {}",
            self.broadcast_duration_count.load(Ordering::Relaxed)
        );

        let _ = writeln!(out, "# TYPE uchat_push_enqueued_total counter");
        let _ = writeln!(
            out,
            "uchat_push_enqueued_total {}",
            self.push_enqueued_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_delivered_total counter");
        let _ = writeln!(
            out,
            "uchat_push_delivered_total {}",
            self.push_delivered_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_failed_total counter");
        let _ = writeln!(
            out,
            "uchat_push_failed_total {}",
            self.push_failed_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_skipped_total counter");
        let _ = writeln!(
            out,
            "uchat_push_skipped_total {}",
            self.push_skipped_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_suppressed_total counter");
        let _ = writeln!(
            out,
            "uchat_push_suppressed_total {}",
            self.push_suppressed_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_outbox_pending gauge");
        let _ = writeln!(
            out,
            "uchat_push_outbox_pending {}",
            self.push_outbox_pending.load(Ordering::Relaxed)
        );

        let _ = writeln!(out, "# TYPE uchat_media_uploads_total counter");
        let _ = writeln!(
            out,
            "uchat_media_uploads_total {}",
            self.media_upload_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_media_upload_bytes_total counter");
        let _ = writeln!(
            out,
            "uchat_media_upload_bytes_total {}",
            self.media_upload_bytes_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_media_upload_rejected_total counter");
        let _ = writeln!(
            out,
            "uchat_media_upload_rejected_total {}",
            self.media_upload_rejected_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_media_thumbnails_total counter");
        let _ = writeln!(
            out,
            "uchat_media_thumbnails_total {}",
            self.media_thumbnails_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_media_cleanup_deleted_total counter");
        let _ = writeln!(
            out,
            "uchat_media_cleanup_deleted_total {}",
            self.media_cleanup_deleted_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_push_dead_letter_total counter");
        let _ = writeln!(
            out,
            "uchat_push_dead_letter_total {}",
            self.push_dead_letter_total.load(Ordering::Relaxed)
        );
        let _ = writeln!(out, "# TYPE uchat_archived_messages_total counter");
        let _ = writeln!(
            out,
            "uchat_archived_messages_total {}",
            self.archived_messages_total.load(Ordering::Relaxed)
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_expected_metric_names() {
        let rendered = METRICS.render_prometheus();
        assert!(rendered.contains("uchat_http_requests_total"));
        assert!(rendered.contains("uchat_http_request_duration_seconds_bucket"));
        assert!(rendered.contains("uchat_ws_connections"));
        assert!(rendered.contains("uchat_push_outbox_pending"));
        assert!(rendered.contains("uchat_media_thumbnails_total"));
        assert!(rendered.contains("uchat_push_dead_letter_total"));
        assert!(rendered.contains("uchat_messages_total{scope=\"group\"}"));
    }
}
