use super::build;
use crate::Result;
use crate::client::Subtitles;
use crate::models::{
    AsSent, GuessitInfo, SubtitleCue, SubtitleCueWindow, SubtitleDeleteOptions, SubtitleModOptions,
    SubtitleSyncOptions, SubtitleTracks, SubtitleTranslateOptions, SubtitleUpload, TranslateSource,
};
use crate::models::{MediaRef, MediaTarget, SubtitleFlags};

impl Subtitles<'_> {
    /// Searches for and downloads a subtitle for an episode or movie.
    ///
    /// Sends `PATCH /api/{episodes|movies}/subtitles` with the ISO 639-1
    /// `language` code.
    /// Bazarr queues the search as a job, so success means it was queued, not
    /// that a subtitle was found.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have downloaded the
    /// subtitle; inspect server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have downloaded and saved the subtitle.
    pub async fn download(
        self,
        target: MediaTarget,
        language: &str,
        flags: SubtitleFlags,
    ) -> Result<()> {
        self.client
            .send(build::subtitles_download(target, language, flags))
            .await
    }

    /// Deletes an external subtitle from an episode or movie.
    ///
    /// Sends `DELETE /api/{episodes|movies}/subtitles`. Fill `options` with
    /// the `path` from the target's `subtitles` list and its associated
    /// `language` and `flags`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have deleted the subtitle;
    /// inspect server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have deleted the subtitle on disk.
    pub async fn delete(self, target: MediaTarget, options: &SubtitleDeleteOptions) -> Result<()> {
        self.client
            .send(build::subtitles_delete(target, options))
            .await
    }

    /// Uploads a subtitle file for an episode or movie.
    ///
    /// Sends `POST /api/{episodes|movies}/subtitles` as multipart form data. A
    /// [`SubtitleUpload`] keeps a subtitle extension Bazarr accepts in its
    /// filename. Bazarr saves the file in a queued job, so success means it
    /// received the file.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] if Bazarr rejects the filename, media identifiers, or any other
    /// request value, or returns another non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have stored the uploaded
    /// subtitle; inspect server state before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have received and saved the uploaded file.
    pub async fn upload(
        self,
        target: MediaTarget,
        language: &str,
        flags: SubtitleFlags,
        upload: SubtitleUpload,
    ) -> Result<()> {
        self.client
            .send(build::subtitles_upload(target, language, flags, upload))
            .await
    }

    /// Synchronizes an external subtitle with its episode or movie.
    ///
    /// Sends `PATCH /api/subtitles` with `action=sync` for the subtitle at
    /// `path` on `target`.
    /// Each [`Option`] in `options` is sent only when set. Bazarr queues the
    /// synchronization as a job, so success means it was queued, not that it
    /// finished.
    ///
    /// The quality ratios in `options` are [`SyncRatio`](crate::models::SyncRatio)
    /// values, already range-checked when they were built.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] when Bazarr rejects the request or returns another non-success
    /// response. When [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have queued
    /// the synchronization job; check the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have queued the synchronization job.
    pub async fn sync(
        self,
        target: MediaRef,
        language: &str,
        path: &str,
        options: &SubtitleSyncOptions,
    ) -> Result<()> {
        self.client
            .send(build::subtitles_sync(target, language, path, options))
            .await
    }

    /// Translates a subtitle into another language.
    ///
    /// Sends `PATCH /api/subtitles` with `action=translate` for `target`.
    /// `source` selects either an external file, sent as `path`, or an embedded
    /// track, sent as `subtitles_id`; never both. Every field of `options` is
    /// always sent.
    /// Bazarr detects the source language and uses an online translation
    /// service; it queues the translation as a job, so success means it was
    /// queued, not that it finished.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] with status 400 when Bazarr cannot detect the source language, or
    /// for any other non-success response. When [`crate::Error::outcome_unknown`] is `true`,
    /// Bazarr may already have queued the translation job; check the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have queued the translation job.
    pub async fn translate(
        self,
        target: MediaRef,
        target_language: &str,
        source: &TranslateSource,
        options: &SubtitleTranslateOptions,
    ) -> Result<()> {
        self.client
            .send(build::subtitles_translate(
                target,
                target_language,
                source,
                options,
            ))
            .await
    }

    /// Extracts an embedded subtitle track to an external subtitle file.
    ///
    /// Sends `PATCH /api/subtitles` with `action=extract` and no `path`.
    /// `target` identifies the episode or movie;
    /// `subtitles_id` is [`Subtitle::id`](crate::models::Subtitle::id) on an
    /// embedded entry of that item's `subtitles` list.
    ///
    /// Success means Bazarr queued the extraction as a job, not that it
    /// finished. An image-based track (HTTP 415) or a failed extraction
    /// (HTTP 409) is reported only in that job, not by this call.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] with status 404 when `target` names no known episode or movie, or
    /// for any other non-success response. When [`crate::Error::outcome_unknown`] is `true`,
    /// Bazarr may already have queued the extraction job; check the jobs list before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have queued the extraction job.
    pub async fn extract(self, target: MediaRef, subtitles_id: i64, language: &str) -> Result<()> {
        self.client
            .send(build::subtitles_extract(target, subtitles_id, language))
            .await
    }

    /// Applies a named modification to an external subtitle.
    ///
    /// Sends `PATCH /api/subtitles` with `options.mod_name` as the action.
    /// Its type, [`SubtitleMod`](crate::models::SubtitleMod), accepts only the
    /// modifications Bazarr has.
    /// `target` identifies the episode or movie owning the subtitle.
    ///
    /// Bazarr rewrites the file at `options.path`. For `remove_HI` it deletes
    /// that file instead and writes the result as the language's normal
    /// subtitle, replacing that file if it exists. It keeps no copy.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// and [`crate::Error::Api`] for any other non-success response. When
    /// [`crate::Error::outcome_unknown`] is `true`, Bazarr may already have rewritten the subtitle
    /// on disk; inspect it before retrying.
    ///
    /// # Cancel safety
    ///
    /// This method is **not** cancel safe. Dropping the future aborts the HTTP request, but Bazarr
    /// may already have modified the subtitle on disk.
    pub async fn apply_mod(self, target: MediaRef, options: &SubtitleModOptions) -> Result<()> {
        self.client
            .send(build::subtitles_mod(target, options))
            .await
    }

    /// Fetches audio and subtitle tracks for a media file.
    ///
    /// Sends `GET /api/subtitles` and unwraps the `data` envelope.
    /// `subtitles_path` identifies the external subtitle being synchronized;
    /// supply its owning episode or movie as `media` to resolve the media
    /// file, sent as `sonarrEpisodeId` or `radarrMovieId`.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn tracks(
        self,
        subtitles_path: &str,
        media: Option<MediaRef>,
    ) -> Result<AsSent<SubtitleTracks>> {
        self.client
            .send(build::subtitles_tracks(subtitles_path, media))
            .await
    }

    /// Infers season, episode, and language metadata from subtitle filenames.
    ///
    /// Sends `GET /api/subtitles/info`, repeats `filenames[]`, and unwraps the
    /// `data` envelope.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn info(
        self,
        filenames: impl IntoIterator<Item: AsRef<str>>,
    ) -> Result<Vec<AsSent<GuessitInfo>>> {
        self.client.send(build::subtitles_info(filenames)).await
    }

    /// Fetches parsed cues from an external subtitle file.
    ///
    /// Sends `GET /api/subtitles/contents` with `subtitle_path` and unwraps the
    /// `data` envelope.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn contents(self, subtitle_path: &str) -> Result<Vec<AsSent<SubtitleCue>>> {
        self.client
            .send(build::subtitles_contents(subtitle_path))
            .await
    }

    /// Fetches the cues in `[start, start + length)` from an external subtitle
    /// file, with the file's total cue count.
    ///
    /// Sends the same `GET /api/subtitles/contents` request as
    /// [`Subtitles::contents`](Self::contents): Bazarr has no server-side paging
    /// here, so the whole file is still fetched. Cues outside the window are
    /// skipped while decoding rather than built, so they are not checked
    /// against the cue shape. A `start` at or past the end yields no cues.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] or [`crate::Error::Timeout`] on transport failure,
    /// [`crate::Error::Redirected`] on a 3xx response, [`crate::Error::Authentication`] or
    /// [`crate::Error::Forbidden`] on auth failure, [`crate::Error::RateLimited`] on HTTP 429,
    /// [`crate::Error::Api`] for any other non-success response, and
    /// [`crate::Error::Deserialization`] if the success body does not decode.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping the future aborts the in-flight HTTP request with no
    /// server-side effect.
    pub async fn contents_window(
        self,
        subtitle_path: &str,
        start: usize,
        length: usize,
    ) -> Result<SubtitleCueWindow> {
        self.client
            .send(build::subtitles_contents_window(
                subtitle_path,
                start,
                length,
            ))
            .await
    }
}
