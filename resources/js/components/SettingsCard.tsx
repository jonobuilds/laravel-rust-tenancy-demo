import { Form } from '@inertiajs/react';

import Card from '@/components/Card';
import type { WorkspaceSettings } from '@/types/demo';
import { usePath } from '@/components/usePath';

const swatches = ['#22B3AE', '#F2A33A', '#5B6CF0', '#E2536B', '#3E9B4F', '#8A5CD1'];

export default function SettingsCard({ settings }: { settings: WorkspaceSettings }) {
    const path = usePath();
    return (
        <Card
            title="Settings"
            aside={<span className="text-xs text-muted">Stored in the package's settings store</span>}
        >
            <Form action={path('/settings')} method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <fieldset>
                            <legend className="text-sm font-semibold">Accent colour</legend>
                            <div className="mt-2 flex flex-wrap gap-2">
                                {swatches.map((swatch) => (
                                    <label key={swatch} className="cursor-pointer">
                                        <input
                                            type="radio"
                                            name="accent"
                                            value={swatch}
                                            defaultChecked={settings.accent.toUpperCase() === swatch}
                                            className="peer sr-only"
                                        />
                                        <span
                                            className="block size-8 rounded-full ring-2 ring-transparent ring-offset-2 peer-checked:ring-ink peer-focus-visible:ring-teal-text"
                                            style={{ background: swatch }}
                                        />
                                        <span className="sr-only">{swatch}</span>
                                    </label>
                                ))}
                            </div>
                            {errors.accent && <p className="mt-1 text-sm text-danger">{errors.accent}</p>}
                        </fieldset>
                        <div className="text-sm">
                            <p className="font-semibold">Primary domain</p>
                            <p className="mt-1 font-mono text-[13px]">{settings.primary_domain}</p>
                            <p className="mt-1 text-muted">
                                Requests on the path fallback (<code>/t/key</code>) are redirected here.
                            </p>
                        </div>
                        <div>
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-md bg-ink px-4 py-2 text-sm font-semibold text-white disabled:opacity-60"
                            >
                                Save
                            </button>
                        </div>
                    </>
                )}
            </Form>
        </Card>
    );
}
