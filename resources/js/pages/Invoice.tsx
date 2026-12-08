import { Form, Head, router, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import Card from '@/components/Card';
import { when } from '@/components/when';
import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import { usePath } from '@/components/usePath';

interface InvoiceView {
    workspace: string;
    workspace_name?: string;
    error?: string;
    database?: string;
    client?: string;
    amount?: string;
    status?: string;
    receipt_sent_at?: string | null;
    paid_at?: string | null;
    workflow?: string;
    unique_key?: string;
    run_id?: string | null;
    run_status?: string;
    current_step?: string;
    steps_done?: string[];
    waiting_for?: string | null;
    resume_host?: string;
}

interface Props {
    invoices: InvoiceView[];
    steps: string[];
}

export default function Invoice({ invoices, steps }: Props) {
    const path = usePath();
    const { workspace } = usePage().props;
    const moving = invoices.some((invoice) => invoice.run_status === 'pending' || invoice.run_status === 'running');

    // While a run is advancing on a worker, look again every few seconds.
    useEffect(() => {
        if (!moving) return;
        const timer = window.setTimeout(() => router.reload({ only: ['invoices'] }), 2500);
        return () => window.clearTimeout(timer);
    }, [moving, invoices]);

    return (
        <WorkspaceLayout
            title="Invoice #42 workflow"
            intro={
                <>
                    Both showcases have an Invoice #42, and both started the same workflow under the same unique key,{' '}
                    <code className="text-[13px] text-ink">invoice-42</code>. They're two separate runs: approving one
                    never touches the other. Read live, each inside its own workspace, with{' '}
                    <code className="text-[13px] text-ink">workflows::as_tenant</code>.
                </>
            }
        >
            <Head title="Invoice #42" />

            <div className="grid gap-6 lg:grid-cols-2">
                {invoices.map((invoice) => {
                    const mine = invoice.workspace === workspace?.key;
                    const done = invoice.steps_done ?? [];
                    return (
                        <Card
                            key={invoice.workspace}
                            title={invoice.workspace_name ?? invoice.workspace}
                            aside={
                                mine ? (
                                    <span className="rounded-full bg-teal-soft px-2 py-0.5 text-xs font-semibold text-teal-text">
                                        You're signed in here
                                    </span>
                                ) : (
                                    <span className="text-xs text-muted">Another workspace</span>
                                )
                            }
                        >
                            {invoice.error ? (
                                <p className="text-sm text-muted">{invoice.error}</p>
                            ) : (
                                <>
                                    <dl className="grid grid-cols-[6rem_1fr] gap-y-1 text-sm">
                                        <dt className="text-muted">Client</dt>
                                        <dd>{invoice.client}</dd>
                                        <dt className="text-muted">Amount</dt>
                                        <dd className="font-mono">{invoice.amount}</dd>
                                        <dt className="text-muted">Invoice</dt>
                                        <dd className="capitalize">{invoice.status}</dd>
                                    </dl>
                                    <ol className="mt-5 flex flex-col gap-2">
                                        {steps.map((step) => {
                                            const complete =
                                                done.includes(step) ||
                                                (step === 'manager approval' && done.includes('send receipt')) ||
                                                invoice.run_status === 'completed';
                                            const current = !complete && invoice.current_step === step;
                                            return (
                                                <li key={step} className="flex items-center gap-3 text-sm">
                                                    <span
                                                        aria-hidden
                                                        className={
                                                            'grid size-5 place-items-center rounded-full text-[11px] font-bold ' +
                                                            (complete
                                                                ? 'bg-teal text-ink'
                                                                : current
                                                                  ? 'bg-amber text-ink'
                                                                  : 'border border-line bg-white text-muted')
                                                        }
                                                    >
                                                        {complete ? '✓' : ''}
                                                    </span>
                                                    <span
                                                        className={
                                                            current ? 'font-semibold' : complete ? '' : 'text-muted'
                                                        }
                                                    >
                                                        {step}
                                                    </span>
                                                    {current && step === 'manager approval' && (
                                                        <span className="text-xs text-muted">waiting for a resume</span>
                                                    )}
                                                </li>
                                            );
                                        })}
                                    </ol>
                                    {invoice.receipt_sent_at && (
                                        <p className="mt-3 text-xs text-muted">
                                            Receipt sent {when(invoice.receipt_sent_at)} (log mailer)
                                        </p>
                                    )}
                                    {mine && invoice.waiting_for && (
                                        <Form action={path('/invoice/approve')} method="post" className="mt-5">
                                            {({ processing }) => (
                                                <button
                                                    type="submit"
                                                    disabled={processing}
                                                    className="rounded-md bg-teal px-4 py-2 text-sm font-semibold text-ink disabled:opacity-60"
                                                >
                                                    Approve as manager
                                                </button>
                                            )}
                                        </Form>
                                    )}
                                </>
                            )}
                        </Card>
                    );
                })}
            </div>

            <section aria-labelledby="where" className="panel-dark overflow-x-auto p-5">
                <h3 id="where" className="text-sm font-semibold text-white">
                    Where each run lives
                </h3>
                <table className="mt-4 w-full min-w-[40rem] text-left text-[13px]">
                    <thead className="label text-xs">
                        <tr>
                            <th className="py-1.5 pr-4 font-normal">Workspace</th>
                            <th className="py-1.5 pr-4 font-normal">Database</th>
                            <th className="py-1.5 pr-4 font-normal">Workflow</th>
                            <th className="py-1.5 pr-4 font-normal">Unique key</th>
                            <th className="py-1.5 pr-4 font-normal">Current step</th>
                            <th className="py-1.5 font-normal">Resume URL host</th>
                        </tr>
                    </thead>
                    <tbody className="value">
                        {invoices.map((invoice) => (
                            <tr key={invoice.workspace} className="border-t border-ink-3">
                                <td className="py-2 pr-4">{invoice.workspace}</td>
                                <td className="py-2 pr-4">{invoice.database ?? '—'}</td>
                                <td className="py-2 pr-4">{invoice.workflow ?? '—'}</td>
                                <td className="py-2 pr-4">{invoice.unique_key ?? '—'}</td>
                                <td className="py-2 pr-4">{invoice.current_step ?? '—'}</td>
                                <td className="py-2">{invoice.resume_host ?? '—'}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
                <p className="label mt-4 text-xs">
                    The store files each run under its workspace (tenant:acme:invoice-42, tenant:globex:invoice-42), so
                    the same key never meets. Both runs are reset every night.
                </p>
            </section>
        </WorkspaceLayout>
    );
}
