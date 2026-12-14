// Докачка волны Live: остаток очереди, дедупликация порций и контроллер,
// который держит один запрос за раз и отступает после ошибки.

export const LIVE_REFILL = {
  /** Сколько треков просим у сессии за раз. */
  batch: 20,
  /** Докачиваем, когда после текущего трека осталось не больше. */
  threshold: 5,
  /** Пауза перед повтором после ошибки; растёт вдвое до потолка. */
  baseBackoffMs: 10000,
  maxBackoffMs: 60000,
};

/** Сколько треков очереди прозвучит после текущего. */
export function remainingAfterCurrent(queueLength, index) {
  const length = Number(queueLength) || 0;
  const current = Number.isFinite(index) ? index : -1;
  return Math.max(0, length - current - 1);
}

/** Порция без дублей: только треки с id, которых ещё нет в очереди. */
export function freshTracks(queue, batch) {
  const existing = new Set((queue || []).map((track) => track?.id).filter(Boolean));
  return (batch || []).filter((track) => track?.id && !existing.has(track.id));
}

export class LiveRefill {
  constructor({ fetchNext, getQueue, append, now = () => Date.now(), settings = LIVE_REFILL }) {
    this.fetchNext = fetchNext;
    this.getQueue = getQueue;
    this.append = append;
    this.now = now;
    this.settings = settings;
    this.reset();
  }

  /** Новая сессия: сбрасываем и «запрос в полёте», и backoff. */
  reset() {
    this.loading = false;
    this.clearBackoff();
  }

  /** Успешная докачка (в том числе через queueend) обнуляет счётчик ошибок. */
  clearBackoff() {
    this.failures = 0;
    this.nextAttemptAt = 0;
  }

  /** Можно просить порцию: нет запроса в полёте и backoff истёк. */
  available() {
    return !this.loading && this.now() >= this.nextAttemptAt;
  }

  /** Смена трека: докачиваем заранее, если после текущего осталось ≤ threshold. */
  async onTrackChange(index) {
    if (!this.available()) return 0;
    if (remainingAfterCurrent(this.getQueue().length, index) > this.settings.threshold) return 0;
    this.loading = true;
    try {
      const batch = await this.fetchNext(this.settings.batch);
      // Очередь могла измениться, пока шёл запрос: сверяемся со свежей.
      const fresh = freshTracks(this.getQueue(), batch);
      if (fresh.length) this.append(fresh);
      this.clearBackoff();
      return fresh.length;
    } catch (error) {
      this.failures += 1;
      const delay = Math.min(
        this.settings.baseBackoffMs * 2 ** (this.failures - 1),
        this.settings.maxBackoffMs,
      );
      this.nextAttemptAt = this.now() + delay;
      throw error;
    } finally {
      this.loading = false;
    }
  }
}
