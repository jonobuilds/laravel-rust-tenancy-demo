import { usePage } from '@inertiajs/react';

const rows: { key: keyof NonNullable<ReturnType<typeof useResolved>>; label: string }[] = [
    { key: 'tenant', label: 'Tenant' },
    { key: 'identified_by', label: 'Identified by' },
    { key: 'database', label: 'current_database()' },
    { key: 'database_user', label: 'current_user' },
    { key: 'session_cookie', label: 'Session cookie scope' },
    { key: 'cache_store', label: 'Cache store' },
    { key: 'queue_tag', label: 'Queue tag' },
    { key: 'trace_span', label: 'Trace span' },
];

function useResolved() {
    return usePage().props.resolved;
}

/** "How this request was resolved", filled from the live request on every tenant page. */
export default function RequestPanel() {
    const resolved = useResolved();
    if (!resolved) {
        return null;
    }

    return (
        <section aria-labelledby="resolved-heading" className="panel-dark p-5">
            <h2 id="resolved-heading" className="text-sm font-semibold tracking-wide text-white">
                How this request was resolved
            </h2>
            <p className="label mt-1 text-xs">Read from this request just now, not written into the page.</p>
            <dl className="mt-4 grid gap-x-6 gap-y-2 text-sm sm:grid-cols-[max-content_1fr]">
                {rows.map((row) => (
                    <div key={row.key} className="contents">
                        <dt className="label font-mono text-xs leading-6">{row.label}</dt>
                        <dd className="value min-w-0 break-all text-[13px] leading-6">{resolved[row.key]}</dd>
                    </div>
                ))}
            </dl>
        </section>
    );
}
