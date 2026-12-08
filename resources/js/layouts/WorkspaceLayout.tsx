import { Link, router, usePage } from '@inertiajs/react';
import type { CSSProperties, ReactNode } from 'react';

import DemoBanner from '@/components/DemoBanner';
import RequestPanel from '@/components/RequestPanel';
import SiteFooter from '@/components/SiteFooter';
import { usePath } from '@/components/usePath';

const menu = [
    { href: '/dashboard', label: 'Overview' },
    { href: '/projects', label: 'Projects' },
    { href: '/lab', label: 'Isolation lab' },
    { href: '/invoice', label: 'Invoice workflow' },
    { href: '/jobs', label: 'Jobs and cache' },
    { href: '/settings', label: 'Settings' },
];

interface Props {
    title: string;
    intro?: ReactNode;
    children: ReactNode;
}

export default function WorkspaceLayout({ title, intro, children }: Props) {
    const path = usePath();
    const page = usePage();
    const { workspace, auth, other_showcase, central_url } = page.props;
    const current = page.url.split('?')[0];
    const style = workspace?.accent ? ({ '--workspace-accent': workspace.accent } as CSSProperties) : undefined;

    return (
        <div className="flex min-h-dvh flex-col" style={style}>
            <DemoBanner />
            <header className="border-b border-line bg-white">
                <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-6 gap-y-2 px-6 py-4">
                    <a href={central_url} className="font-display text-sm font-semibold text-muted hover:text-ink">
                        Tenancy demo
                    </a>
                    <div className="flex min-w-0 items-center gap-3">
                        <span
                            aria-hidden
                            className="size-3 shrink-0 rounded-full"
                            style={{ background: 'var(--workspace-accent, #22B3AE)' }}
                        />
                        <h1 className="truncate font-display text-lg font-semibold">{workspace?.name}</h1>
                        {workspace?.showcase && (
                            <span className="rounded-full bg-amber-soft px-2.5 py-0.5 text-xs font-medium text-ink ring-1 ring-amber">
                                Showcase · resets at midnight
                            </span>
                        )}
                    </div>
                    <code className="text-xs text-muted">{workspace?.host}</code>
                    <div className="ms-auto flex items-center gap-3 text-sm">
                        {auth.user && <span className="text-muted">{auth.user.email}</span>}
                        {auth.user && (
                            <button
                                type="button"
                                onClick={() => router.post(path('/logout'))}
                                className="rounded-md border border-line px-3 py-1.5 font-medium hover:bg-ground"
                            >
                                Sign out
                            </button>
                        )}
                    </div>
                </div>
            </header>

            <div className="mx-auto grid w-full max-w-6xl flex-1 gap-8 px-6 py-8 lg:grid-cols-[13rem_1fr]">
                <nav aria-label="Workspace" className="flex flex-col gap-6">
                    <ul className="flex flex-wrap gap-1 lg:flex-col">
                        {menu.map((item) => {
                            const active = current === item.href || current.startsWith(item.href + '/');
                            return (
                                <li key={item.href}>
                                    <Link
                                        href={item.href}
                                        aria-current={active ? 'page' : undefined}
                                        className={
                                            'block rounded-md px-3 py-2 text-sm font-medium ' +
                                            (active ? 'bg-ink text-white' : 'text-ink hover:bg-white')
                                        }
                                    >
                                        {item.label}
                                    </Link>
                                </li>
                            );
                        })}
                    </ul>
                    {other_showcase && (
                        <p className="rounded-md border border-dashed border-line p-3 text-xs leading-5 text-muted">
                            Open{' '}
                            <a
                                className="font-medium text-teal-text underline"
                                href={other_showcase.url}
                                target="_blank"
                                rel="noreferrer"
                            >
                                {other_showcase.name}
                            </a>{' '}
                            in another tab: you're signed out there. Each workspace has its own users and its own
                            sessions.
                        </p>
                    )}
                </nav>

                <main className="flex min-w-0 flex-col gap-8">
                    <div>
                        <h2 className="font-display text-2xl font-semibold">{title}</h2>
                        {intro && <div className="mt-2 max-w-2xl text-muted">{intro}</div>}
                    </div>
                    {children}
                    <RequestPanel />
                </main>
            </div>
            <SiteFooter />
        </div>
    );
}
