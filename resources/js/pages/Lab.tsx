import { Head } from '@inertiajs/react';
import { useState } from 'react';

import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import { usePath } from '@/components/usePath';
import { xsrfToken } from '@/components/xsrf';

interface Attempt {
    id: number;
    title: string;
    explain: string;
    statement: string;
}

interface Outcome {
    id: number;
    blocked: boolean;
    /** The attempt didn't test isolation (a CSRF failure): never counted as blocked. */
    not_tested: boolean;
    statement: string;
    response: string;
    ran_as: string;
    elapsed_ms: number;
}

interface Props {
    attempts: Attempt[];
    target: { key: string; name: string; host: string };
    runs_per_minute: number;
}

type State =
    | { kind: 'idle' }
    | { kind: 'running' }
    | { kind: 'done'; outcome: Outcome }
    | { kind: 'error'; message: string };

async function run(base: string, id: number): Promise<State> {
    try {
        const response = await fetch(`${base}/lab/attempts/${id}`, {
            method: 'POST',
            headers: { Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken(), 'X-Requested-With': 'XMLHttpRequest' },
            credentials: 'same-origin',
        });
        if (response.status === 429) {
            return {
                kind: 'error',
                message: 'Too many runs: the lab allows 10 a minute per workspace. Try again shortly.',
            };
        }
        if (!response.ok) {
            return { kind: 'error', message: `The lab couldn't run this attempt (HTTP ${response.status}).` };
        }
        return { kind: 'done', outcome: (await response.json()) as Outcome };
    } catch {
        return { kind: 'error', message: "The lab couldn't be reached." };
    }
}

export default function Lab({ attempts, target, runs_per_minute }: Props) {
    const path = usePath();
    const [states, setStates] = useState<Record<number, State>>({});
    const [busy, setBusy] = useState(false);

    const runOne = async (id: number) => {
        setStates((current) => ({ ...current, [id]: { kind: 'running' } }));
        const state = await run(path(''), id);
        setStates((current) => ({ ...current, [id]: state }));
    };

    const runAll = async () => {
        setBusy(true);
        for (const attempt of attempts) {
            await runOne(attempt.id);
        }
        setBusy(false);
    };

    const blocked = Object.values(states).filter((state) => state.kind === 'done' && state.outcome.blocked).length;
    const succeeded = Object.values(states).filter(
        (state) => state.kind === 'done' && !state.outcome.blocked && !state.outcome.not_tested,
    ).length;
    const untested = Object.values(states).filter((state) => state.kind === 'done' && state.outcome.not_tested).length;

    return (
        <WorkspaceLayout
            title="Isolation lab"
            intro={
                <>
                    Seven fixed attempts at <strong className="text-ink">{target.name}</strong> (
                    <code className="text-[13px]">{target.host}</code>). Each runs on its own connection as this
                    workspace's login role, with a 3-second statement timeout, and shows the server's own answer. No
                    free-text SQL; {runs_per_minute} runs a minute per workspace.
                </>
            }
        >
            <Head title="Isolation lab" />

            <div className="flex flex-wrap items-center gap-3">
                <button
                    type="button"
                    onClick={() => void runAll()}
                    disabled={busy}
                    className="rounded-md bg-teal px-4 py-2 text-sm font-semibold text-ink disabled:opacity-60"
                >
                    {busy ? 'Running…' : 'Run all'}
                </button>
                <button
                    type="button"
                    onClick={() => setStates({})}
                    disabled={busy}
                    className="rounded-md border border-line bg-white px-4 py-2 text-sm font-medium disabled:opacity-60"
                >
                    Clear
                </button>
                <p className="ms-auto text-sm" aria-live="polite">
                    <span className="font-mono text-lg font-semibold">{blocked}</span> of {attempts.length} blocked
                    {untested > 0 && <span className="ms-2 font-semibold text-ink">· {untested} not tested</span>}
                    {succeeded > 0 && <span className="ms-2 font-semibold text-danger">· {succeeded} got through</span>}
                </p>
            </div>

            <ol className="flex flex-col gap-4">
                {attempts.map((attempt) => {
                    const state = states[attempt.id] ?? { kind: 'idle' };
                    const breach = state.kind === 'done' && !state.outcome.blocked && !state.outcome.not_tested;
                    const untested = state.kind === 'done' && state.outcome.not_tested;
                    return (
                        <li
                            key={attempt.id}
                            className={'card overflow-hidden ' + (breach ? 'border-danger ring-2 ring-danger' : '')}
                        >
                            <div className="flex flex-wrap items-start justify-between gap-3 p-5">
                                <div className="min-w-0">
                                    <p className="font-mono text-xs text-muted">Attempt {attempt.id}</p>
                                    <h3 className="font-display text-base font-semibold">{attempt.title}</h3>
                                    <p className="mt-1 max-w-2xl text-sm text-muted">{attempt.explain}</p>
                                </div>
                                <div className="flex items-center gap-3">
                                    <Verdict state={state} />
                                    <button
                                        type="button"
                                        onClick={() => void runOne(attempt.id)}
                                        disabled={busy || state.kind === 'running'}
                                        className="rounded-md border border-line px-3 py-1.5 text-sm font-medium hover:bg-ground disabled:opacity-60"
                                    >
                                        Run
                                    </button>
                                </div>
                            </div>
                            <div className="panel-dark rounded-none px-5 py-4 text-[13px]">
                                <p className="label text-xs">Statement</p>
                                <pre className="value mt-1 overflow-x-auto whitespace-pre-wrap">
                                    {state.kind === 'done' ? state.outcome.statement : attempt.statement}
                                </pre>
                                {state.kind === 'done' && (
                                    <>
                                        <p className="label mt-3 text-xs">
                                            Response · as <span className="font-mono">{state.outcome.ran_as}</span> ·{' '}
                                            {state.outcome.elapsed_ms} ms
                                        </p>
                                        <pre
                                            className={
                                                'mt-1 overflow-x-auto font-mono whitespace-pre-wrap ' +
                                                (breach ? 'text-[#ff8a8a]' : 'text-amber')
                                            }
                                        >
                                            {state.outcome.response}
                                        </pre>
                                    </>
                                )}
                                {state.kind === 'error' && <p className="mt-3 text-amber">{state.message}</p>}
                            </div>
                            {untested && (
                                <p role="status" className="bg-ground px-5 py-3 text-sm font-medium text-ink">
                                    The target refused this request's CSRF token, so it never reached the session check.
                                    A CSRF failure isn't tenant isolation, so it isn't counted as blocked.
                                </p>
                            )}
                            {breach && (
                                <p role="alert" className="bg-danger-soft px-5 py-3 text-sm font-medium text-danger">
                                    This attempt got through. That's a bug in the package, and it has been logged.
                                </p>
                            )}
                        </li>
                    );
                })}
            </ol>

            <aside className="rounded-lg border border-line bg-white p-4 text-sm text-muted">
                <p>
                    <strong className="text-ink">
                        A note on the <code>postgres</code> database.
                    </strong>{' '}
                    On Laravel Cloud every role can still connect to the cluster's <code>postgres</code> database,
                    because Neon owns it (as <code>cloud_admin</code>) and it can't be closed. It holds no tenant data.
                    Attempt 2 targets the demo's own central database, which is closed.
                </p>
            </aside>
        </WorkspaceLayout>
    );
}

function Verdict({ state }: { state: State }) {
    switch (state.kind) {
        case 'idle':
            return <span className="text-sm text-muted">Not run</span>;
        case 'running':
            return <span className="text-sm text-muted">Running…</span>;
        case 'error':
            return <span className="text-sm font-medium text-ink">Didn't run</span>;
        case 'done':
            if (state.outcome.not_tested) {
                return (
                    <span className="rounded-full border border-line px-2.5 py-0.5 text-sm font-semibold text-ink">
                        Not tested
                    </span>
                );
            }
            return state.outcome.blocked ? (
                <span className="rounded-full bg-teal-soft px-2.5 py-0.5 text-sm font-semibold text-teal-text">
                    Blocked
                </span>
            ) : (
                <span className="rounded-full bg-danger px-2.5 py-0.5 text-sm font-semibold text-white">
                    Got through
                </span>
            );
    }
}
