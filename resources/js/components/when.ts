/** A timestamp as a short local date and time. */
export function when(value: string | null | undefined): string {
    if (!value) return '—';
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return value;
    return date.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

/** How long until a timestamp, as "in 23 h 10 min". */
export function until(value: string | null | undefined): string {
    if (!value) return '—';
    const ms = new Date(value).getTime() - Date.now();
    if (Number.isNaN(ms)) return value;
    if (ms <= 0) return 'due now';
    const minutes = Math.round(ms / 60000);
    const hours = Math.floor(minutes / 60);
    return hours > 0 ? `in ${hours} h ${minutes % 60} min` : `in ${minutes} min`;
}
