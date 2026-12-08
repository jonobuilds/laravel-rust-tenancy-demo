import { Form, Head, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import DemoBanner from '@/components/DemoBanner';
import SiteFooter from '@/components/SiteFooter';

interface Showcase {
    key: string;
    name: string;
    host: string;
    url: string;
    database: string;
    role: string;
}

interface Props {
    in_use: number;
    limit: number;
    showcases: Showcase[];
}

const steps = [
    ['Claim', 'take a database from the pending pool: made and migrated ahead of time'],
    ['Rename', 'rename it to the new workspace, with a random key such as quiet-otter'],
    ['Own role', 'give the workspace its own login role, which can reach only its database'],
    ['Redirect', "send you to the workspace's own subdomain to sign up"],
    ['Refill', 'top the pool back up in the background, so the next visitor is as quick'],
];

const tour = [
    ['Subdomain', 'Your workspace lives at its own host. The tenant comes from the subdomain.', 'SubdomainResolver'],
    [
        'Sign-in scoping',
        'Sign up, then open the other showcase: you are signed out there.',
        'BindSessionToTenant, per-tenant users',
    ],
    [
        'Isolation lab',
        "Seven fixed attempts at another workspace's data, with the server's real answer.",
        'A login role per tenant',
    ],
    ['Invoice #42', 'The same workflow key in two workspaces, two separate runs.', 'workflows::as_tenant'],
    [
        'Jobs and cache',
        'A queued job runs inside your workspace; the same cache key holds two values.',
        'TenantAware jobs, tenancy-database cache',
    ],
    [
        'Rolling migration',
        'Every night a harmless migration rolls out: canary first, then batches of five.',
        'tenants:migrate --rolling',
    ],
];

export default function Landing({ in_use, limit, showcases }: Props) {
    const { central_url, status } = usePage().props;
    const [count, setCount] = useState(in_use);

    // "N of 50 workspaces in use" stays live while the page is open (a light poll, only while visible).
    useEffect(() => {
        const tick = async () => {
            if (document.visibilityState !== 'visible') return;
            try {
                const response = await fetch('/workspaces/count', { headers: { Accept: 'application/json' } });
                if (response.ok) setCount(((await response.json()) as { in_use: number }).in_use);
            } catch {
                // The count is a nicety; keep the last one.
            }
        };
        const timer = window.setInterval(() => void tick(), 15000);
        return () => window.clearInterval(timer);
    }, []);

    const full = count >= limit;

    return (
        <div className="flex min-h-dvh flex-col">
            <Head title="Get your own workspace" />
            <DemoBanner />

            <header className="mx-auto flex w-full max-w-6xl items-center justify-between px-6 py-5">
                <a href={central_url} className="font-display text-base font-semibold">
                    Tenancy demo
                </a>
                <nav className="flex gap-5 text-sm text-muted">
                    <a className="hover:text-ink" href="/under-the-hood">
                        Under the hood
                    </a>
                    <a className="hover:text-ink" href="https://jonobuilds.github.io/laravel-rust-tenancy/">
                        Documentation
                    </a>
                </nav>
            </header>

            <main className="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-16 px-6 pt-10 pb-20">
                <section className="grid items-start gap-10 lg:grid-cols-[1.15fr_1fr]">
                    <div>
                        <p className="font-mono text-xs tracking-wide text-teal-text uppercase">
                            laravel-rust-tenancy · a database and a role per tenant
                        </p>
                        <h1 className="mt-4 font-display text-4xl leading-tight font-semibold text-balance sm:text-5xl">
                            Get your own workspace. Then try to break into someone else's.
                        </h1>
                        <p className="mt-5 max-w-xl text-lg text-muted">
                            Each workspace has its own PostgreSQL database, its own login role, its own users and its
                            own cache. The isolation lab lets you try seven ways across, and shows the server's answer.
                        </p>

                        <Form action="/workspaces" method="post" className="mt-8 flex flex-wrap items-center gap-4">
                            {({ processing }) => (
                                <>
                                    <button
                                        type="submit"
                                        disabled={processing || full}
                                        className="rounded-lg bg-teal px-5 py-3 font-semibold text-ink shadow-sm hover:brightness-95 disabled:cursor-not-allowed disabled:opacity-60"
                                    >
                                        {processing ? 'Creating…' : 'Create a workspace'}
                                    </button>
                                    <p className="text-sm text-muted" aria-live="polite">
                                        <span className="font-mono font-semibold text-ink">{count}</span> of{' '}
                                        <span className="font-mono">{limit}</span> workspaces in use
                                        {full && ' · full for now, try again later'}
                                    </p>
                                </>
                            )}
                        </Form>
                        {status && (
                            <p role="alert" className="mt-3 text-sm font-medium text-danger">
                                {status}
                            </p>
                        )}
                    </div>

                    <div className="panel-dark p-6">
                        <h2 className="text-sm font-semibold text-white">What happens when you click</h2>
                        <ol className="mt-4 flex flex-col gap-3">
                            {steps.map(([name, text], index) => (
                                <li key={name} className="grid grid-cols-[1.75rem_1fr] gap-2 text-sm">
                                    <span className="font-mono text-amber">{String(index + 1).padStart(2, '0')}</span>
                                    <span>
                                        <span className="font-semibold text-white">{name}</span>
                                        <span className="label">: {text}</span>
                                    </span>
                                </li>
                            ))}
                        </ol>
                    </div>
                </section>

                <section aria-labelledby="showcases">
                    <h2 id="showcases" className="font-display text-xl font-semibold">
                        Two showcase workspaces
                    </h2>
                    <p className="mt-1 text-muted">Kept for everyone to try, and reset every night at midnight.</p>
                    <div className="mt-5 grid gap-4 sm:grid-cols-2">
                        {showcases.map((showcase) => (
                            <a
                                key={showcase.key}
                                href={showcase.url}
                                className="card group block p-5 hover:border-teal"
                            >
                                <div className="flex items-center justify-between">
                                    <h3 className="font-display text-lg font-semibold">{showcase.name}</h3>
                                    <span className="text-sm font-medium text-teal-text group-hover:underline">
                                        Open →
                                    </span>
                                </div>
                                <dl className="mt-4 grid grid-cols-[6rem_1fr] gap-y-1.5 text-sm">
                                    <dt className="text-muted">Host</dt>
                                    <dd className="font-mono text-[13px] break-all">{showcase.host}</dd>
                                    <dt className="text-muted">Database</dt>
                                    <dd className="font-mono text-[13px] break-all">{showcase.database}</dd>
                                    <dt className="text-muted">Role</dt>
                                    <dd className="font-mono text-[13px] break-all">{showcase.role}</dd>
                                </dl>
                            </a>
                        ))}
                    </div>
                </section>

                <section aria-labelledby="tour">
                    <h2 id="tour" className="font-display text-xl font-semibold">
                        A ten-minute tour
                    </h2>
                    <ol className="mt-5 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                        {tour.map(([name, text, feature], index) => (
                            <li key={name} className="card p-5">
                                <span className="font-mono text-xs text-muted">Stop {index + 1}</span>
                                <h3 className="mt-1 font-display font-semibold">{name}</h3>
                                <p className="mt-2 text-sm text-muted">{text}</p>
                                <p className="mt-3 font-mono text-xs text-teal-text">{feature}</p>
                            </li>
                        ))}
                    </ol>
                </section>
            </main>

            <SiteFooter />
        </div>
    );
}
