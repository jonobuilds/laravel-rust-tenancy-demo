import { usePage } from '@inertiajs/react';
import type { CSSProperties, ReactNode } from 'react';

import DemoBanner from '@/components/DemoBanner';
import RequestPanel from '@/components/RequestPanel';
import SiteFooter from '@/components/SiteFooter';

interface Props {
    title: string;
    description: string;
    footer?: ReactNode;
    children: ReactNode;
}

export default function AuthLayout({ title, description, footer, children }: Props) {
    const { workspace, central_url } = usePage().props;
    const style = workspace?.accent ? ({ '--workspace-accent': workspace.accent } as CSSProperties) : undefined;

    return (
        <div className="flex min-h-dvh flex-col" style={style}>
            <DemoBanner />
            <main className="mx-auto flex w-full max-w-5xl flex-1 flex-col items-center gap-8 px-6 py-12">
                <div className="text-center">
                    <a href={central_url} className="font-display text-sm font-semibold text-muted hover:text-ink">
                        Tenancy demo
                    </a>
                    {workspace && (
                        <>
                            <p className="mt-3 flex items-center justify-center gap-2 font-display text-xl font-semibold">
                                <span
                                    aria-hidden
                                    className="size-3 rounded-full"
                                    style={{ background: 'var(--workspace-accent, #22B3AE)' }}
                                />
                                {workspace.name}
                            </p>
                            <p className="mt-1 font-mono text-xs text-muted">{workspace.host}</p>
                        </>
                    )}
                </div>

                <div className="w-full max-w-sm">
                    <div className="card p-6">
                        <div className="mb-6 text-center">
                            <h1 className="font-display text-xl font-semibold">{title}</h1>
                            <p className="mt-2 text-sm text-muted">{description}</p>
                        </div>
                        {children}
                    </div>
                    {footer && <p className="mt-6 text-center text-sm text-muted">{footer}</p>}
                </div>

                <div className="w-full max-w-2xl">
                    <RequestPanel />
                </div>
            </main>
            <SiteFooter />
        </div>
    );
}
