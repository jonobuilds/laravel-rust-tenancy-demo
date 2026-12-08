import type { ReactNode } from 'react';

export default function Card({ title, aside, children }: { title: string; aside?: ReactNode; children: ReactNode }) {
    return (
        <section className="card p-5">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
                <h3 className="font-display text-base font-semibold">{title}</h3>
                {aside}
            </div>
            <div className="mt-4">{children}</div>
        </section>
    );
}
