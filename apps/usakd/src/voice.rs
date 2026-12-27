//! PHASE 3 ses orkestrasyonu: mikrofon yakalama, VAD, yerel STT, TTS kuyruğu,
//! PipeWire oynatma ve kesme (barge-in) davranışı.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tracing::{debug, warn};
use usak_audio::{
    pcm16_to_wav, EnergyVad, PwCapture, PwPlayback, CAPTURE_SAMPLE_RATE, MAX_CAPTURE_SECONDS,
};
use usak_ipc::{AckPayload, EventPayload, IpcError};
use usak_stt::SttProvider;
use usak_tts::TtsProvider;

use crate::daemon::DaemonState;

const PARTIAL_INTERVAL: Duration = Duration::from_millis(1200);
const MIN_CAPTURE_SAMPLES: usize = (CAPTURE_SAMPLE_RATE as usize) / 4;

pub(crate) struct TtsJob {
    pub generation: u64,
    pub conversation_id: String,
    pub session_id: String,
    pub message_id: String,
    pub text: String,
}

#[derive(Debug)]
enum CaptureSignal {
    StopFinalize,
    Cancel,
}

pub struct VoiceRuntime {
    pub state: String,
    pub partial: String,
    pub transcript: String,
    pub error: Option<String>,
    pub playback: String,
    pub listening: bool,
    capture_tx: Option<mpsc::Sender<CaptureSignal>>,
    pub conversation_id: Option<String>,
}

impl Default for VoiceRuntime {
    fn default() -> Self {
        Self {
            state: "idle".to_string(),
            partial: String::new(),
            transcript: String::new(),
            error: None,
            playback: "idle".to_string(),
            listening: false,
            capture_tx: None,
            conversation_id: None,
        }
    }
}

impl DaemonState {
    pub fn set_voice_state(&self, state: &str, detail: Option<String>) {
        let (changed, conversation_id, event_detail) = {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let changed = voice.state != state || detail.is_some();
            voice.state = state.to_string();
            if let Some(detail) = &detail {
                voice.error = Some(detail.clone());
            } else if state != "error" && state != "interrupted" {
                // Önceki hata (ör. sessiz kayıt reddi) yeni bir aşamaya
                // (agent_speaking, sending, idle...) taşınmamalı; istemci
                // aksi halde bayat hata metnini gösterip tepkiyi siliyor.
                voice.error = None;
            }
            // Hata ayrıntısı yalnızca hata/kesinti durumlarında yayınlanır.
            let event_detail = detail;
            let conversation_id = voice.conversation_id.clone();
            (changed, conversation_id, event_detail)
        };
        if changed {
            self.publish_event(
                EventPayload::VoiceStateChanged {
                    state: state.to_string(),
                    detail: event_detail,
                },
                conversation_id,
                None,
                None,
            );
        }
    }

    fn publish_playback(&self, state: &str, job: &TtsJob, detail: Option<String>) {
        let detail_for_voice = detail.clone();
        {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.playback = state.to_string();
            if let Some(detail) = detail {
                voice.error = Some(detail);
            }
        }
        self.publish_event(
            EventPayload::PlaybackStateChanged {
                state: state.to_string(),
                message_id: Some(job.message_id.clone()),
            },
            Some(job.conversation_id.clone()),
            Some(job.session_id.clone()),
            None,
        );
        if let Some(detail) = detail_for_voice {
            if matches!(state, "failed") {
                self.set_voice_state("error", Some(detail));
            }
        }
    }

    /// TTS kuyruğuna bir cümle ekler. Kuyruk dolduysa sessizce büyütmez.
    pub fn enqueue_speech(
        &self,
        conversation_id: &str,
        session_id: &str,
        message_id: &str,
        text: String,
    ) {
        if self.tts.is_none() {
            if !self.tts_error_notified.swap(true, Ordering::SeqCst) {
                let detail = "Yerel TTS çalışma zamanı bulunamadı (Piper/model)".to_string();
                self.publish_event(
                    EventPayload::PlaybackStateChanged {
                        state: "failed".to_string(),
                        message_id: Some(message_id.to_string()),
                    },
                    Some(conversation_id.to_string()),
                    Some(session_id.to_string()),
                    None,
                );
                self.set_voice_state("error", Some(detail));
            }
            return;
        }
        let generation = self.playback_generation.load(Ordering::SeqCst);
        let job = TtsJob {
            generation,
            conversation_id: conversation_id.to_string(),
            session_id: session_id.to_string(),
            message_id: message_id.to_string(),
            text,
        };
        if let Err(error) = self.tts_tx.try_send(job) {
            warn!(error = %error, "TTS kuyruğu dolu; cümle düşürüldü");
            self.publish_event(
                EventPayload::PlaybackStateChanged {
                    state: "failed".to_string(),
                    message_id: Some(message_id.to_string()),
                },
                Some(conversation_id.to_string()),
                Some(session_id.to_string()),
                None,
            );
        }
    }

    /// O an çalan sesi ve bekleyen TTS parçalarını geçersiz kılar.
    /// Ajanın aktif turn'ünü iptal etmez.
    pub fn stop_audio(&self, user_requested: bool) {
        let new_generation = self.playback_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.stop_tx.send(new_generation);
        let (was_active, state_after, conversation_id) = {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let was_active = matches!(voice.playback.as_str(), "preparing" | "playing");
            if was_active {
                voice.playback = "interrupted".to_string();
                if voice.state == "agent_speaking" {
                    voice.state = "interrupted".to_string();
                }
            }
            let conversation_id = voice.conversation_id.clone();
            (was_active, voice.state.clone(), conversation_id)
        };
        if was_active {
            self.publish_event(
                EventPayload::PlaybackStateChanged {
                    state: "interrupted".to_string(),
                    message_id: None,
                },
                conversation_id.clone(),
                None,
                None,
            );
            self.publish_event(
                EventPayload::VoiceStateChanged {
                    state: state_after,
                    detail: None,
                },
                conversation_id,
                None,
                None,
            );
        } else if user_requested {
            debug!("stop_audio istendi ancak aktif oynatma yok");
        }
    }

    pub async fn voice_listen_start(
        self: &Arc<Self>,
        conversation_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let local_session_id = self
            .conversation_index
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned()
            .ok_or_else(|| IpcError::not_found("konuşma bulunamadı".to_string()))?;
        let has_runtime = self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains_key(&local_session_id);
        if !has_runtime {
            return Err(IpcError::conflict(
                "Oturum bellekte değil; önce oturumu Sürdür (Resume) edin.".to_string(),
            ));
        }
        let Some(stt) = self.stt.clone() else {
            return Err(IpcError::unavailable(
                "Yerel STT çalışma zamanı/modeli bulunamadı (whisper-server + Türkçe model)."
                    .to_string(),
            ));
        };
        {
            let voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if voice.listening {
                return Err(IpcError::conflict("Zaten dinleniyor.".to_string()));
            }
            if matches!(voice.state.as_str(), "transcribing" | "sending") {
                return Err(IpcError::conflict(
                    "Önceki konuşma hâlâ işleniyor; kısa bir süre bekleyin.".to_string(),
                ));
            }
        }
        // TTS oynatılıyorsa yalnızca sesi durdur (ajan iptal edilmez).
        self.stop_audio(true);
        let (signal_tx, signal_rx) = mpsc::channel::<CaptureSignal>(4);
        {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.listening = true;
            voice.state = "listening".to_string();
            voice.partial.clear();
            voice.transcript.clear();
            voice.error = None;
            voice.playback = "idle".to_string();
            voice.capture_tx = Some(signal_tx);
            voice.conversation_id = Some(conversation_id.to_string());
        }
        self.publish_event(
            EventPayload::VoiceStateChanged {
                state: "listening".to_string(),
                detail: None,
            },
            Some(conversation_id.to_string()),
            Some(local_session_id.clone()),
            None,
        );
        let weak = Arc::downgrade(self);
        let conversation = conversation_id.to_string();
        let source_target = self.selected_source();
        tokio::spawn(run_capture(
            weak,
            conversation,
            local_session_id,
            signal_rx,
            source_target,
            stt,
        ));
        Ok(AckPayload {
            ok: true,
            message: "Mikrofon dinleniyor.".to_string(),
        })
    }

    /// Dikte mantığında tek çağrı: kayıt yokken dinlemeyi başlatır, kayıt
    /// varken bitirir; nihai transkript `run_capture` tarafından ajana
    /// gönderilir. Global kısayol ve widget tıklaması bunu kullanır.
    pub async fn voice_listen_toggle(
        self: &Arc<Self>,
        conversation_id: &str,
    ) -> Result<AckPayload, IpcError> {
        let (listening, state) = {
            let voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            (voice.listening, voice.state.clone())
        };
        if listening {
            return Ok(self.voice_listen_stop());
        }
        if matches!(state.as_str(), "transcribing" | "sending") {
            return Err(IpcError::conflict(
                "Ses hâlâ yazıya dökülüyor; lütfen bekleyin.".to_string(),
            ));
        }
        // Ajan yanıt üretirken de kayıt başlatılabilir: barge-in ve hızlı
        // komutlar ("sesi durdur", "kaydı iptal et", "dur"...) STT'ye
        // ulaşabilsin. Normal metnin ajana gönderimi zaten `submit_chat`
        // içindeki tek-aktif-tur korumasına takılır; komutlar ise ondan önce
        // yerel olarak işlenir.
        self.voice_listen_start(conversation_id).await
    }

    pub fn voice_listen_stop(&self) -> AckPayload {
        let sender = self
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .capture_tx
            .clone();
        match sender {
            Some(sender) => {
                if sender.try_send(CaptureSignal::StopFinalize).is_err() {
                    return AckPayload {
                        ok: false,
                        message: "Durdurma isteği kuyruğa yazılamadı.".to_string(),
                    };
                }
                AckPayload {
                    ok: true,
                    message: "Kayıt bitiriliyor ve yazıya dökülüyor.".to_string(),
                }
            }
            None => AckPayload {
                ok: true,
                message: "Etkin kayıt yok.".to_string(),
            },
        }
    }

    pub fn voice_listen_cancel(&self) -> AckPayload {
        let sender = self
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .capture_tx
            .clone();
        match sender {
            Some(sender) => {
                if sender.try_send(CaptureSignal::Cancel).is_err() {
                    return AckPayload {
                        ok: false,
                        message: "İptal isteği kuyruğa yazılamadı.".to_string(),
                    };
                }
                AckPayload {
                    ok: true,
                    message: "Kayıt iptal ediliyor.".to_string(),
                }
            }
            None => AckPayload {
                ok: false,
                message: "Etkin kayıt yok.".to_string(),
            },
        }
    }

    pub fn stop_audio_request_sync(&self) -> AckPayload {
        self.stop_audio(true);
        AckPayload {
            ok: true,
            message: "Seslendirme durduruldu.".to_string(),
        }
    }
}

async fn run_capture(
    weak: Weak<DaemonState>,
    conversation_id: String,
    session_id: String,
    mut signals: mpsc::Receiver<CaptureSignal>,
    source_target: Option<String>,
    stt: Arc<usak_stt::WhisperServerStt>,
) {
    let Some(state) = weak.upgrade() else { return };
    let mut capture = match PwCapture::start(source_target.as_deref()).await {
        Ok(capture) => capture,
        Err(error) => {
            state.finish_capture_failure(
                &conversation_id,
                &session_id,
                format!("Mikrofon yakalama başlatılamadı: {error}"),
            );
            return;
        }
    };
    let max_samples = CAPTURE_SAMPLE_RATE as usize * MAX_CAPTURE_SECONDS;
    let mut pcm: Vec<i16> = Vec::with_capacity(16_000 * 8);
    let mut vad = EnergyVad::default();
    let mut read_buffer = [0u8; 4096];
    let mut pending_byte: Option<u8> = None;
    let mut partial_handle: Option<JoinHandle<Option<String>>> = None;
    let mut last_partial = Instant::now();
    let mut stop_requested = false;
    let mut cancelled = false;
    let mut stream_broken = false;
    let mut pcm_capped = false;

    loop {
        // Tamamlanmış kısmi transkript varsa al.
        let partial_done = partial_handle
            .as_ref()
            .map(|handle| handle.is_finished())
            .unwrap_or(false);
        if partial_done {
            if let Some(handle) = partial_handle.take() {
                if let Ok(Some(text)) = handle.await {
                    let text = text.trim().to_string();
                    if !text.is_empty() {
                        if let Ok(mut voice) = state.voice.lock() {
                            voice.partial = text.clone();
                        }
                        state.publish_event(
                            EventPayload::TranscriptPartial { text },
                            Some(conversation_id.clone()),
                            Some(session_id.clone()),
                            None,
                        );
                    }
                }
            }
        }
        tokio::select! {
            biased;
            signal = signals.recv() => {
                match signal {
                    Some(CaptureSignal::StopFinalize) => { stop_requested = true; break; }
                    Some(CaptureSignal::Cancel) => { cancelled = true; break; }
                    None => { stop_requested = true; break; }
                }
            }
            read = capture.read_bytes(&mut read_buffer) => {
                match read {
                    Ok(0) => { stream_broken = true; break; }
                    Ok(n) => {
                        let bytes = &read_buffer[..n];
                        let mut samples = Vec::with_capacity(n.div_ceil(2));
                        let mut index = 0usize;
                        if let Some(first) = pending_byte.take() {
                            if n > 0 {
                                samples.push(i16::from_le_bytes([first, bytes[0]]));
                                index = 1;
                            }
                        }
                        while index + 1 < bytes.len() {
                            samples.push(i16::from_le_bytes([bytes[index], bytes[index + 1]]));
                            index += 2;
                        }
                        if index < bytes.len() {
                            pending_byte = Some(bytes[index]);
                        }
                        if !pcm_capped {
                            let remaining = max_samples.saturating_sub(pcm.len());
                            if samples.len() > remaining {
                                samples.truncate(remaining);
                                pcm_capped = true;
                            }
                            pcm.extend_from_slice(&samples);
                        }
                        vad.process(&samples);
                        let should_partial = partial_handle.is_none()
                            && vad.saw_speech()
                            && pcm.len() >= (CAPTURE_SAMPLE_RATE as usize * 3 / 5)
                            && last_partial.elapsed() >= PARTIAL_INTERVAL;
                        if should_partial {
                            last_partial = Instant::now();
                            let wav = pcm16_to_wav(CAPTURE_SAMPLE_RATE, 1, &pcm);
                            let stt_for_partial = Arc::clone(&stt);
                            partial_handle = Some(tokio::spawn(async move {
                                match stt_for_partial.transcribe(&wav).await {
                                    Ok(result) => {
                                        let text = result.text.trim().to_string();
                                        if text.is_empty() { None } else { Some(text) }
                                    }
                                    Err(error) => {
                                        debug!(error = %error, "kısmi STT başarısız");
                                        None
                                    }
                                }
                            }));
                        }
                    }
                    Err(error) => {
                        debug!(error = %error, "mikrofon okuma hatası");
                        stream_broken = true;
                        break;
                    }
                }
            }
        }
    }

    capture.shutdown().await;
    if let Some(mut handle) = partial_handle.take() {
        if tokio::time::timeout(Duration::from_secs(5), &mut handle)
            .await
            .is_err()
        {
            handle.abort();
        }
    }
    if cancelled {
        if let Ok(mut voice) = state.voice.lock() {
            voice.listening = false;
            voice.capture_tx = None;
            voice.partial.clear();
            voice.playback = "idle".to_string();
        }
        state.set_voice_state("idle", None);
        return;
    }
    if stream_broken && !stop_requested {
        state.finish_capture_failure(
            &conversation_id,
            &session_id,
            "Mikrofon bağlantısı kesildi (pw-record akışı sonlandı).".to_string(),
        );
        return;
    }
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.listening = false;
        voice.capture_tx = None;
        voice.partial.clear();
    }
    if pcm.len() < MIN_CAPTURE_SAMPLES {
        // Yanlışlıkla tek tıklama normaldir; kırmızı hata yerine sessizce
        // hazır duruma dön ve kısa bir bilgi olayı yayınla.
        state.finish_capture_failure(
            &conversation_id,
            &session_id,
            "Kayıt çok kısa; mikrofona basılı tutup konuşun.".to_string(),
        );
        state.set_voice_state("idle", None);
        return;
    }
    if !vad.saw_speech() {
        // Sessiz kayıtta whisper bazen hayali metin üretebilir; VAD hiç
        // konuşma görmediyse STT'ye hiç göndermeden reddet.
        state.finish_capture_failure(
            &conversation_id,
            &session_id,
            "Konuşma algılanamadı; tekrar deneyin.".to_string(),
        );
        return;
    }
    state.set_voice_state("transcribing", None);

    let wav = pcm16_to_wav(CAPTURE_SAMPLE_RATE, 1, &pcm);
    let result = tokio::time::timeout(Duration::from_secs(180), stt.transcribe(&wav)).await;
    let text = match result {
        Ok(Ok(result)) => result.text.trim().to_string(),
        Ok(Err(error)) => {
            state.finish_capture_failure(
                &conversation_id,
                &session_id,
                format!("STT hatası: {error}"),
            );
            return;
        }
        Err(_) => {
            state.finish_capture_failure(
                &conversation_id,
                &session_id,
                "STT zaman aşımına uğradı.".to_string(),
            );
            return;
        }
    };
    if text.is_empty() {
        state.finish_capture_failure(
            &conversation_id,
            &session_id,
            "Konuşma algılanamadı; lütfen tekrar deneyin.".to_string(),
        );
        return;
    }
    // Deterministik sesli acil durdurma: LLM'e gönderilmeden önce yalnızca
    // tam ifade eşleşmesiyle çalışır; ajanı ve sesi anında durdurur.
    if let Some(phrase) = safeword_phrase(&text) {
        state.stop_audio(true);
        let had_active_turn = state
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&session_id)
            .map(|runtime| runtime.active_turn.is_some())
            .unwrap_or(false);
        if had_active_turn {
            if let Err(error) = state.cancel_chat(&conversation_id).await {
                warn!(error = %error, "safeword sonrası ajan iptal edilemedi");
            }
        }
        {
            let mut voice = state
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.transcript = text.clone();
            voice.partial.clear();
            voice.playback = "idle".to_string();
        }
        state.publish_event(
            EventPayload::TranscriptFinal { text },
            Some(conversation_id.clone()),
            Some(session_id.clone()),
            None,
        );
        let detail = if had_active_turn {
            format!("Acil durdurma (\"{phrase}\"): ajan ve ses durduruldu.")
        } else {
            format!("Acil durdurma (\"{phrase}\"): ses durduruldu.")
        };
        state.set_voice_state("interrupted", Some(detail));
        return;
    }
    // Deterministik hızlı sesli komutlar: model/ajan çağrılmadan mevcut
    // oynatmayı durdurur veya kaydı ajana göndermeden atar.
    if let Some(command) = quick_command(&text) {
        if command == QuickCommand::StopAudio {
            state.stop_audio(true);
        }
        {
            let mut voice = state
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.transcript = text.clone();
            voice.partial.clear();
            voice.playback = "idle".to_string();
        }
        state.publish_event(
            EventPayload::TranscriptFinal { text },
            Some(conversation_id.clone()),
            Some(session_id.clone()),
            None,
        );
        let detail = match command {
            QuickCommand::StopAudio => "Hızlı komut: ses durduruldu; ajan çağrılmadı.".to_string(),
            QuickCommand::DiscardTranscript => {
                "Hızlı komut: kayıt gönderilmedi; ajan çağrılmadı.".to_string()
            }
        };
        state.set_voice_state("interrupted", Some(detail));
        return;
    }
    {
        let mut voice = state
            .voice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        voice.transcript = text.clone();
        voice.partial.clear();
        voice.playback = "idle".to_string();
    }
    state.publish_event(
        EventPayload::TranscriptFinal { text: text.clone() },
        Some(conversation_id.clone()),
        Some(session_id.clone()),
        None,
    );
    state.set_voice_state("sending", None);
    if let Err(error) = state.submit_chat(&conversation_id, text, true).await {
        state.publish_event(
            EventPayload::TurnFailed {
                message_id: None,
                message: error.message.clone(),
                auth_required: error.guidance.is_some(),
                auth_guidance: error.guidance.clone(),
            },
            Some(conversation_id),
            Some(session_id),
            None,
        );
        state.set_voice_state("error", Some(error.message));
    }
}

impl DaemonState {
    fn finish_capture_failure(&self, conversation_id: &str, session_id: &str, message: String) {
        {
            let mut voice = self
                .voice
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            voice.listening = false;
            voice.capture_tx = None;
            voice.partial.clear();
            voice.playback = "idle".to_string();
        }
        self.publish_event(
            EventPayload::TranscriptFailed {
                message: message.clone(),
            },
            Some(conversation_id.to_string()),
            Some(session_id.to_string()),
            None,
        );
        self.set_voice_state("error", Some(message));
    }
}

/// İşin nesli hâlâ güncel mi? Bu kontrol aynı zamanda izleme kanalındaki
/// eski (iş kuyruğa girmeden önce oluşmuş) nesil artışını "görüldü" işaretler;
/// aksi halde sonraki `changed()` hemen döner ve ilk cümle sessizce atlanır.
fn generation_is_current(stop_rx: &mut watch::Receiver<u64>, generation: u64) -> bool {
    let current = *stop_rx.borrow_and_update();
    generation == current
}

/// Bir sonraki cümle için önceden başlatılmış sentez görevi.
const TTS_PREFETCH_DEPTH: usize = 2;

struct PrefetchedSpeech {
    job: TtsJob,
    handle: JoinHandle<Result<usak_tts::SynthesizedAudio, usak_tts::TtsError>>,
}

fn queue_prefetch(
    job: TtsJob,
    tts: &Arc<dyn TtsProvider>,
    prefetched: &mut VecDeque<PrefetchedSpeech>,
) {
    let tts = Arc::clone(tts);
    let text = job.text.clone();
    let handle = tokio::spawn(async move { tts.synthesize(&text).await });
    prefetched.push_back(PrefetchedSpeech { job, handle });
}

fn abort_prefetched(prefetched: &mut VecDeque<PrefetchedSpeech>) {
    while let Some(item) = prefetched.pop_front() {
        item.handle.abort();
    }
}

/// Kuyrukta hazır bekleyen cümleleri (aynı nesilden) sentezlemeye başlar.
/// Dönüş değeri: kanal kapanmışsa `true`.
fn fill_prefetched_now(
    receiver: &mut mpsc::Receiver<TtsJob>,
    prefetched: &mut VecDeque<PrefetchedSpeech>,
    tts: &Arc<dyn TtsProvider>,
    generation: u64,
) -> bool {
    while prefetched.len() < TTS_PREFETCH_DEPTH {
        match receiver.try_recv() {
            Ok(next) => {
                if next.generation != generation {
                    continue;
                }
                queue_prefetch(next, tts, prefetched);
            }
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => return true,
        }
    }
    false
}

pub(crate) async fn tts_worker(
    weak: Weak<DaemonState>,
    mut receiver: mpsc::Receiver<TtsJob>,
    tts: Option<Arc<dyn TtsProvider>>,
    mut stop_rx: watch::Receiver<u64>,
) {
    let mut prefetched: VecDeque<PrefetchedSpeech> = VecDeque::new();

    loop {
        let (job, audio) = if let Some(item) = prefetched.pop_front() {
            let PrefetchedSpeech { job, handle } = item;
            if !generation_is_current(&mut stop_rx, job.generation) {
                handle.abort();
                abort_prefetched(&mut prefetched);
                continue;
            }
            let Some(state) = weak.upgrade() else {
                handle.abort();
                abort_prefetched(&mut prefetched);
                break;
            };
            state.publish_playback("preparing", &job, None);
            state.set_voice_state("agent_speaking", None);
            let mut handle = handle;
            let abort_handle = handle.abort_handle();
            let synthesized = tokio::select! {
                _ = stop_rx.changed() => {
                    abort_handle.abort();
                    abort_prefetched(&mut prefetched);
                    continue;
                }
                result = &mut handle => result,
            };
            match synthesized {
                Ok(Ok(audio)) => {
                    if job.generation != *stop_rx.borrow() {
                        abort_prefetched(&mut prefetched);
                        state.publish_playback("interrupted", &job, None);
                        state.set_voice_state("interrupted", None);
                        continue;
                    }
                    (job, audio)
                }
                Ok(Err(error)) => {
                    state.publish_playback("failed", &job, Some(format!("TTS hatası: {error}")));
                    continue;
                }
                Err(join_error) => {
                    if join_error.is_cancelled() {
                        continue;
                    }
                    state.publish_playback(
                        "failed",
                        &job,
                        Some(format!("TTS görevi başarısız: {join_error}")),
                    );
                    continue;
                }
            }
        } else {
            let Some(job) = receiver.recv().await else {
                break;
            };
            if !generation_is_current(&mut stop_rx, job.generation) {
                continue;
            }
            let Some(state) = weak.upgrade() else { break };
            let Some(tts) = tts.as_ref() else {
                continue;
            };
            state.publish_playback("preparing", &job, None);
            state.set_voice_state("agent_speaking", None);

            let synthesize = tts.synthesize(&job.text);
            let audio = tokio::select! {
                _ = stop_rx.changed() => {
                    // `borrow_and_update` sonrasında gelen ilk değişiklik her
                    // zaman yeni bir nesil (durdurma) demektir.
                    continue;
                }
                result = synthesize => match result {
                    Ok(audio) => audio,
                    Err(error) => {
                        let detail = format!("TTS hatası: {error}");
                        state.publish_playback("failed", &job, Some(detail));
                        continue;
                    }
                }
            };
            if job.generation != *stop_rx.borrow() {
                state.publish_playback("interrupted", &job, None);
                state.set_voice_state("interrupted", None);
                continue;
            }
            (job, audio)
        };

        let Some(state) = weak.upgrade() else {
            abort_prefetched(&mut prefetched);
            break;
        };
        let Some(tts_ref) = tts.as_ref() else {
            continue;
        };
        let sink = state.selected_sink();
        let mut playback = match PwPlayback::start(sink.as_deref(), audio.sample_rate).await {
            Ok(playback) => playback,
            Err(error) => {
                abort_prefetched(&mut prefetched);
                state.publish_playback(
                    "failed",
                    &job,
                    Some(format!("Ses çıkışı başlatılamadı: {error}")),
                );
                continue;
            }
        };
        state.publish_playback("playing", &job, None);
        state.publish_event(
            EventPayload::SpeechCaption {
                text: job.text.clone(),
            },
            Some(job.conversation_id.clone()),
            Some(job.session_id.clone()),
            None,
        );
        // Oynatma sürerken sonraki cümleleri sentezlemeye başla; böylece
        // cümleler arası sentez gecikmesi (boşluk) ortadan kalkar.
        let mut receiver_closed =
            fill_prefetched_now(&mut receiver, &mut prefetched, tts_ref, job.generation);
        // Cümle başına PCM16 baytları sınırlı parçalar halinde yazılır.
        let pcm_bytes: Vec<u8> = audio
            .samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();
        let mut interrupted = false;
        let mut write_error: Option<String> = None;
        for chunk in pcm_bytes.chunks(8192) {
            if job.generation != *stop_rx.borrow() {
                interrupted = true;
                break;
            }
            tokio::select! {
                _ = stop_rx.changed() => { interrupted = true; }
                result = playback.write_bytes(chunk) => {
                    if let Err(error) = result {
                        write_error = Some(error.to_string());
                    }
                }
            }
            if interrupted || write_error.is_some() {
                break;
            }
        }
        if interrupted {
            playback.cancel().await;
            abort_prefetched(&mut prefetched);
            state.publish_playback("interrupted", &job, None);
            state.set_voice_state("interrupted", None);
            continue;
        }
        if let Some(error) = write_error {
            playback.cancel().await;
            abort_prefetched(&mut prefetched);
            state.publish_playback("failed", &job, Some(format!("Ses oynatma hatası: {error}")));
            continue;
        }

        // Oynatma tamamlanırken yeni gelen cümleleri de ön-sentezle.
        let finish_future = playback.finish();
        tokio::pin!(finish_future);
        let mut finish_result: Option<Result<(), usak_audio::AudioError>> = None;
        let mut finish_interrupted = false;
        while finish_result.is_none() && !finish_interrupted {
            tokio::select! {
                _ = stop_rx.changed() => {
                    finish_interrupted = true;
                }
                result = &mut finish_future => {
                    finish_result = Some(result);
                }
                next = receiver.recv(), if !receiver_closed
                    && prefetched.len() < TTS_PREFETCH_DEPTH =>
                {
                    match next {
                        Some(next) => {
                            if next.generation == job.generation {
                                queue_prefetch(next, tts_ref, &mut prefetched);
                            }
                        }
                        None => receiver_closed = true,
                    }
                }
            }
        }
        if finish_interrupted {
            // `finish_future` düşürülünce PwPlayback alt süreci öldürülür.
            abort_prefetched(&mut prefetched);
            state.publish_playback("interrupted", &job, None);
            state.set_voice_state("interrupted", None);
            continue;
        }
        let finish_result = finish_result.expect("finish_result doldurulmuş olmalı");
        match finish_result {
            Ok(()) => {
                state.publish_playback("completed", &job, None);
                if prefetched.is_empty() && receiver.is_empty() {
                    let conversation_id = job.conversation_id.clone();
                    let session_id = job.session_id.clone();
                    {
                        let mut voice = state
                            .voice
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if voice.state == "agent_speaking" {
                            voice.state = "idle".to_string();
                            voice.playback = "idle".to_string();
                        }
                    }
                    state.publish_event(
                        EventPayload::VoiceStateChanged {
                            state: "idle".to_string(),
                            detail: None,
                        },
                        Some(conversation_id),
                        Some(session_id),
                        None,
                    );
                }
            }
            Err(error) => {
                abort_prefetched(&mut prefetched);
                state.publish_playback(
                    "failed",
                    &job,
                    Some(format!("Ses oynatma tamamlanamadı: {error}")),
                );
            }
        }
    }
    abort_prefetched(&mut prefetched);
}

#[allow(dead_code)]
fn _assert_send(_: &AtomicBool) {}

/// Sesli acil durdurma ifadeleri (tam ifade eşleşmesi, deterministik).
const SAFEWORD_PHRASES: &[&str] = &[
    "dur",
    "dur dur",
    "dur dur dur",
    "durdur",
    "iptal",
    "iptal et",
    "stop",
    "stop stop",
    "kes",
    "sus",
    "sessiz ol",
];

/// Metni küçük harfe çevirip yalnızca harf/rakam kelimelerine indirger.
/// Türkçe `ı`/`İ` farkını `i` kabul eder; noktalama ve fazla boşluk eşleşmeyi
/// bozmaz. Tam ifade karşılaştırması için kullanılır.
fn normalize_phrase(text: &str) -> String {
    text.split_whitespace()
        .filter_map(|word| {
            let cleaned: String = word
                .to_lowercase()
                .chars()
                .filter(|ch| ch.is_alphanumeric())
                .map(|ch| if ch == 'ı' { 'i' } else { ch })
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(cleaned)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn safeword_phrase(text: &str) -> Option<&'static str> {
    let normalized = normalize_phrase(text);
    SAFEWORD_PHRASES
        .iter()
        .copied()
        .find(|phrase| *phrase == normalized)
}

/// Model/ajan çağrısı olmadan çalışan hızlı sesli komutlar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuickCommand {
    /// Yalnızca o anki TTS oynatmasını durdur (ajan iptal edilmez).
    StopAudio,
    /// Nihai transkripti ajana göndermeden at.
    DiscardTranscript,
}

const STOP_AUDIO_PHRASES: &[&str] = &[
    "sesi durdur",
    "sesi kes",
    "sesi kapat",
    "sesi sustur",
    "sessize al",
];

const DISCARD_TRANSCRIPT_PHRASES: &[&str] = &[
    "kaydi iptal",
    "kaydi iptal et",
    "kaydi sil",
    "kaydi gönderme",
    "bunu gönderme",
    "gönderme",
    "mikrofonu kapat",
];

fn quick_command(text: &str) -> Option<QuickCommand> {
    let normalized = normalize_phrase(text);
    if STOP_AUDIO_PHRASES.contains(&normalized.as_str()) {
        Some(QuickCommand::StopAudio)
    } else if DISCARD_TRANSCRIPT_PHRASES.contains(&normalized.as_str()) {
        Some(QuickCommand::DiscardTranscript)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safeword_matches_exact_phrases_with_punctuation() {
        assert_eq!(safeword_phrase("Dur!"), Some("dur"));
        assert_eq!(safeword_phrase("DUR DUR DUR."), Some("dur dur dur"));
        assert_eq!(safeword_phrase("durdur"), Some("durdur"));
        assert_eq!(safeword_phrase("İptal et."), Some("iptal et"));
        assert_eq!(safeword_phrase("  sessiz   ol "), Some("sessiz ol"));
        assert_eq!(safeword_phrase("STOP"), Some("stop"));
    }

    #[tokio::test]
    async fn preexisting_stop_notification_does_not_drop_current_tts_job() {
        let (tx, mut rx) = watch::channel(0u64);
        tx.send(2).unwrap();
        // İş kuyruğa girmeden önce nesil artmıştı; mevcut iş yine de geçerli.
        assert!(generation_is_current(&mut rx, 2));
        // Eski bildirim tüketilmiş olmalı: değişiklik bekleyişi hemen dönmemeli.
        assert!(
            tokio::time::timeout(Duration::from_millis(40), rx.changed())
                .await
                .is_err()
        );
        // Bundan sonraki gerçek durdurma yakalanır ve eski iş geçersiz olur.
        tx.send(3).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(200), rx.changed())
                .await
                .expect("yeni nesil bildirimi gelmeli")
                .is_ok()
        );
        assert!(!generation_is_current(&mut rx, 2));
        assert!(generation_is_current(&mut rx, 3));
    }

    #[test]
    fn safeword_does_not_match_normal_sentences() {
        assert_eq!(safeword_phrase("lütfen dur"), None);
        assert_eq!(safeword_phrase("dur işaretinde ne yapmalıyım?"), None);
        assert_eq!(safeword_phrase("bunu iptal etmek istiyorum"), None);
        assert_eq!(safeword_phrase(""), None);
        assert_eq!(safeword_phrase("   "), None);
    }

    #[test]
    fn quick_commands_match_exact_turkish_phrases() {
        assert_eq!(quick_command("Sesi durdur!"), Some(QuickCommand::StopAudio));
        assert_eq!(quick_command("sesi kapat."), Some(QuickCommand::StopAudio));
        assert_eq!(
            quick_command("Kaydı iptal et."),
            Some(QuickCommand::DiscardTranscript)
        );
        assert_eq!(
            quick_command("BUNU GÖNDERME"),
            Some(QuickCommand::DiscardTranscript)
        );
        assert_eq!(
            quick_command("mikrofonu kapat"),
            Some(QuickCommand::DiscardTranscript)
        );
    }

    #[test]
    fn quick_commands_do_not_match_sentences() {
        assert_eq!(quick_command("lütfen sesi durdur"), None);
        assert_eq!(quick_command("sesi durdurma zamanı geldi"), None);
        assert_eq!(quick_command("bu kaydı iptal etmek istemiyorum"), None);
        assert_eq!(quick_command("kaydı iptal etmeden gönder"), None);
        assert_eq!(quick_command(""), None);
    }
}
