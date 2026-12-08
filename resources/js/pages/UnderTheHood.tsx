import { Head, usePage } from '@inertiajs/react';

import DemoBanner from '@/components/DemoBanner';
import SiteFooter from '@/components/SiteFooter';
import { until, when } from '@/components/when';

interface Tiles {
    in_use: number;
    limit: number;
    ready_pending: number;
    pending_target: number;
    next_cleanup: string;
    next_deletion: string | null;
    database_server: string;
    total_bytes: number;
}

interface RollingStatus {
    run: string;
    status: string;
    state: string;
    tenants: number;
    canary: number;
    batch_size: number;
    done: number;
    failed: number;
    remaining: number;
    failures: { tenant: string; error: string }[];
    started_at: string | null;
    finished_at: string | null;
    error: string | null;
}

interface Rolling {
    status: RollingStatus | null;
    tonight: string;
    adds_tonight: boolean;
    column: string;
}

interface WorkspaceRow {
    key: string;
    database: string;
    database_exists: boolean;
    error: string | null;
    role: string | null;
    database_bytes: number | null;
    schema: string | null;
    created_at: string | null;
    deletes_at: string | null;
    showcase: boolean;
}

interface FeedEvent {
    tenant: string;
    event: string;
    detail: string;
    created_at: string;
}

interface Props {
    tiles: Tiles;
    rolling: Rolling;
    workspaces: WorkspaceRow[];
    events: FeedEvent[];
    commands_ok: boolean;
}

function bytes(value: number | null | undefined): string {
    if (value === null || value === undefined) return '—';
    if (value < 1024 * 1024) return `${(value / 1024).toFixed(0)} KB`;
    return `${(value / 1024 / 1024).toFixed(1)} MB`;
}

export default function UnderTheHood({ tiles, rolling, workspaces, events, commands_ok }: Props) {
    const { central_url } = usePage().props;
    const status = rolling.status;
    const total = status ? Math.max(status.tenants, 1) : 1;
    const percent = status ? Math.round(((status.done + status.failed) / total) * 100) : 0;
    const failedKeys = new Set(status?.failures.map((failure) => failure.tenant) ?? []);

    return (
        <div className="flex min-h-dvh flex-col">
            <Head title="Under the hood" />
            <DemoBanner />
            <header className="mx-auto flex w-full max-w-6xl items-center justify-between px-6 py-5">
                <a href={central_url} className="font-display text-base font-semibold">
                    Tenancy demo
                </a>
                <a href={central_url} className="text-sm text-muted hover:text-ink">
                    ← Back to the start
                </a>
            </header>

            <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-10 px-6 pt-4 pb-20">
                <div>
                    <h1 className="font-display text-3xl font-semibold">Under the hood</h1>
                    <p className="mt-2 max-w-2xl text-muted">
                        What the package itself reports: <code className="text-ink">tenants:usage</code>,{' '}
                        <code className="text-ink">tenants:list --json</code>, the pending pool and the rolling
                        migration. Read-only, and nothing from inside any workspace.
                    </p>
                    {!commands_ok && (
                        <p className="mt-3 text-sm text-danger">Some figures couldn't be read just now.</p>
                    )}
                </div>

                <section aria-label="Figures" className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                    <Tile
                        label="Live workspaces"
                        value={`${tiles.in_use} / ${tiles.limit}`}
                        note="visitors' (plus 2 showcases)"
                    />
                    <Tile
                        label="Ready pending databases"
                        value={String(tiles.ready_pending)}
                        note={`kept at ${tiles.pending_target}, refilled hourly and after each claim`}
                    />
                    <Tile
                        label="Next clean-up"
                        value={until(tiles.next_cleanup)}
                        note={
                            tiles.next_deletion
                                ? `tenants:delete-due, hourly · next workspace due ${until(tiles.next_deletion)}`
                                : 'tenants:delete-due, hourly · no workspace due'
                        }
                    />
                    <Tile
                        label="Database server"
                        value={tiles.database_server}
                        note={`${bytes(tiles.total_bytes)} across workspaces`}
                    />
                </section>

                <section aria-labelledby="rolling" className="card p-5">
                    <div className="flex flex-wrap items-baseline justify-between gap-2">
                        <h2 id="rolling" className="font-display text-lg font-semibold">
                            Rolling migration
                        </h2>
                        <code className="text-xs text-muted">
                            tenants:migrate --rolling --canary-tenant=acme --batch=5
                        </code>
                    </div>
                    <p className="mt-1 text-sm text-muted">
                        Every night at midnight UTC a harmless migration rolls out:{' '}
                        {rolling.adds_tonight ? 'adds' : 'drops'} the nullable column{' '}
                        <code className="text-ink">{rolling.column}</code> on <code className="text-ink">projects</code>{' '}
                        (tonight: <code className="text-ink">{rolling.tonight}</code>). acme goes first as the canary,
                        then batches of five.
                    </p>
                    {status ? (
                        <>
                            <div className="mt-4 flex flex-wrap items-center justify-between gap-2 text-sm">
                                <span className="font-medium">{status.state}</span>
                                <span className="font-mono text-xs text-muted">
                                    {status.done} done · {status.failed} failed · {status.remaining} remaining ·{' '}
                                    {when(status.started_at)}
                                </span>
                            </div>
                            <div
                                className="mt-2 h-3 overflow-hidden rounded-full bg-ground"
                                role="progressbar"
                                aria-valuenow={percent}
                                aria-valuemin={0}
                                aria-valuemax={100}
                                aria-label="Rollout progress"
                            >
                                <div
                                    className={'h-full ' + (status.failed > 0 ? 'bg-amber' : 'bg-teal')}
                                    style={{ width: `${percent}%` }}
                                />
                            </div>
                            <ul className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-4 lg:grid-cols-6">
                                {workspaces.map((workspace) => {
                                    const failed = failedKeys.has(workspace.key);
                                    return (
                                        <li
                                            key={workspace.key}
                                            className={
                                                'rounded-md px-2.5 py-2 text-xs ' +
                                                (failed ? 'bg-danger-soft text-danger' : 'bg-ground')
                                            }
                                        >
                                            <span className="block truncate font-mono font-medium">
                                                {workspace.key}
                                            </span>
                                            <span className="text-muted">
                                                {failed ? 'failed' : (workspace.schema ?? '—')}
                                                {workspace.key === 'acme' && ' · canary'}
                                            </span>
                                        </li>
                                    );
                                })}
                            </ul>
                        </>
                    ) : (
                        <p className="mt-4 text-sm text-muted">No rollout has run yet. The first one runs tonight.</p>
                    )}
                </section>

                <section aria-labelledby="workspaces" className="card overflow-x-auto p-5">
                    <h2 id="workspaces" className="font-display text-lg font-semibold">
                        Workspaces
                    </h2>
                    <table className="mt-4 w-full min-w-[46rem] text-left text-sm">
                        <thead className="text-xs text-muted">
                            <tr>
                                <th className="py-2 pr-4 font-medium">Key</th>
                                <th className="py-2 pr-4 font-medium">Database</th>
                                <th className="py-2 pr-4 font-medium">Login role</th>
                                <th className="py-2 pr-4 font-medium">Schema</th>
                                <th className="py-2 pr-4 font-medium">Size</th>
                                <th className="py-2 font-medium">Deleted</th>
                            </tr>
                        </thead>
                        <tbody>
                            {workspaces.map((workspace) => (
                                <tr key={workspace.key} className="border-t border-line">
                                    <td className="py-2 pr-4 font-mono text-[13px]">
                                        {workspace.key}
                                        {workspace.showcase && (
                                            <span className="ms-2 rounded bg-amber-soft px-1.5 py-0.5 font-sans text-[11px]">
                                                showcase
                                            </span>
                                        )}
                                    </td>
                                    <td className="py-2 pr-4 font-mono text-[13px]">{workspace.database}</td>
                                    <td className="py-2 pr-4 font-mono text-[13px]">{workspace.role ?? '—'}</td>
                                    <td className="py-2 pr-4">{workspace.error ?? workspace.schema ?? '—'}</td>
                                    <td className="py-2 pr-4 font-mono text-[13px]">
                                        {bytes(workspace.database_bytes)}
                                    </td>
                                    <td className="py-2">
                                        {workspace.showcase ? 'kept' : until(workspace.deletes_at)}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </section>

                <section aria-labelledby="events" className="panel-dark p-5">
                    <h2 id="events" className="text-sm font-semibold text-white">
                        Lifecycle events
                    </h2>
                    <p className="label mt-1 text-xs">The package's own event names, as its listeners receive them.</p>
                    {events.length === 0 ? (
                        <p className="label mt-4 text-sm">None yet.</p>
                    ) : (
                        <ol className="mt-4 flex flex-col gap-1.5 font-mono text-[13px]">
                            {events.map((event, index) => (
                                <li key={index} className="grid gap-x-4 sm:grid-cols-[10rem_12rem_1fr]">
                                    <span className="label">{when(event.created_at)}</span>
                                    <span className="text-amber">{event.event}</span>
                                    <span>
                                        <span className="text-white">{event.tenant}</span>{' '}
                                        <span className="label">{event.detail}</span>
                                    </span>
                                </li>
                            ))}
                        </ol>
                    )}
                </section>
            </main>
            <SiteFooter />
        </div>
    );
}

function Tile({ label, value, note }: { label: string; value: string; note: string }) {
    return (
        <div className="card p-4">
            <p className="text-xs text-muted">{label}</p>
            <p className="mt-1 font-display text-2xl font-semibold">{value}</p>
            <p className="mt-1 text-xs text-muted">{note}</p>
        </div>
    );
}
