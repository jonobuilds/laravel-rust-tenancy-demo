import Card from '@/components/Card';
import { until, when } from '@/components/when';
import type { Life } from '@/types/demo';

export default function LifeCard({ life }: { life: Life }) {
    return (
        <Card
            title="This workspace's life"
            aside={
                <span className="text-xs text-muted">
                    {life.deletes_at ? (
                        <>
                            Deleted <span className="font-medium text-ink">{until(life.deletes_at)}</span> (
                            {when(life.deletes_at)})
                        </>
                    ) : (
                        'Kept: reset nightly'
                    )}
                </span>
            }
        >
            {life.events.length === 0 ? (
                <p className="text-sm text-muted">No lifecycle events recorded yet.</p>
            ) : (
                <ol className="flex flex-col gap-2">
                    {life.events.map((event, index) => (
                        <li key={index} className="grid grid-cols-[9rem_1fr] gap-3 text-sm">
                            <span className="text-muted">{when(event.created_at)}</span>
                            <span>
                                <code className="text-[13px] text-teal-text">{event.event}</code>
                                <span className="text-muted"> {event.detail}</span>
                            </span>
                        </li>
                    ))}
                </ol>
            )}
        </Card>
    );
}
