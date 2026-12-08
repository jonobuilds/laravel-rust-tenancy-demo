import { Form, router, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import Card from '@/components/Card';
import { when } from '@/components/when';
import type { CacheDemo, JobResult } from '@/types/demo';
import { usePath } from '@/components/usePath';

interface Props {
    results: JobResult[];
    waiting: number;
    cache: CacheDemo;
}

export default function JobsCacheCard({ results, waiting, cache }: Props) {
    const path = usePath();
    const { other_showcase, workspace } = usePage().props;

    // While a job is queued, look again every few seconds until it has written back.
    useEffect(() => {
        if (waiting === 0) return;
        const timer = window.setTimeout(() => router.reload({ only: ['jobs'] }), 3000);
        return () => window.clearTimeout(timer);
    }, [waiting, results.length]);

    return (
        <Card title="Jobs and cache">
            <div className="grid gap-6 md:grid-cols-2">
                <div>
                    <h4 className="text-sm font-semibold">A queued job</h4>
                    <p className="mt-1 text-sm text-muted">
                        It's queued from this request, runs on a worker inside this workspace, and writes a row back to
                        this workspace's database.
                    </p>
                    <Form action={path('/jobs')} method="post" className="mt-3">
                        {({ processing }) => (
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-md bg-teal px-4 py-2 text-sm font-semibold text-ink disabled:opacity-60"
                            >
                                Queue a job
                            </button>
                        )}
                    </Form>
                    {waiting > 0 && (
                        <p className="mt-3 text-sm text-muted" aria-live="polite">
                            {waiting} queued, waiting for a worker…
                        </p>
                    )}
                    <ul className="mt-3 flex flex-col gap-2">
                        {results.map((result) => (
                            <li key={result.id} className="rounded-md bg-ground p-3 text-xs">
                                <p className="font-medium text-ink">{result.message}</p>
                                <p className="mt-1 font-mono text-muted">
                                    ran as {result.ran_as_user} on {result.ran_as_database} · {when(result.created_at)}
                                </p>
                            </li>
                        ))}
                    </ul>
                </div>
                <div>
                    <h4 className="text-sm font-semibold">The same cache key, twice</h4>
                    <p className="mt-1 text-sm text-muted">
                        Every workspace reads and writes the key <code className="text-ink">{cache.key}</code>. Each
                        sees only its own value.
                    </p>
                    <Form action={path('/cache')} method="post" resetOnSuccess className="mt-3 flex gap-2">
                        <label className="sr-only" htmlFor="cache-value">
                            Value to cache
                        </label>
                        <input
                            id="cache-value"
                            name="value"
                            required
                            maxLength={60}
                            placeholder={`Something only ${workspace?.name ?? 'this workspace'} sees`}
                            className="min-w-0 flex-1 rounded-md border border-line bg-white px-3 py-2 text-sm"
                        />
                        <button type="submit" className="rounded-md bg-ink px-4 py-2 text-sm font-semibold text-white">
                            Cache it
                        </button>
                    </Form>
                    <div className="mt-3 rounded-md bg-ground p-3 font-mono text-xs">
                        <p className="text-muted">cache::get("{cache.key}") here</p>
                        <p className="mt-1 text-ink">{cache.value === null ? 'null' : JSON.stringify(cache.value)}</p>
                    </div>
                    {other_showcase && (
                        <p className="mt-3 text-sm text-muted">
                            Set a value, then open{' '}
                            <a className="font-medium text-teal-text underline" href={other_showcase.url + '/jobs'}>
                                {other_showcase.name}
                            </a>
                            : the same key there holds its own value, or nothing.
                        </p>
                    )}
                </div>
            </div>
        </Card>
    );
}
