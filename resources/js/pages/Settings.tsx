import { Head } from '@inertiajs/react';

import LifeCard from '@/components/LifeCard';
import SettingsCard from '@/components/SettingsCard';
import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import type { Life, WorkspaceSettings } from '@/types/demo';

export default function Settings({ settings, life }: { settings: WorkspaceSettings; life: Life }) {
    return (
        <WorkspaceLayout title="Settings" intro="Per-workspace settings, kept centrally and keyed by workspace.">
            <Head title="Settings" />
            <SettingsCard settings={settings} />
            <LifeCard life={life} />
        </WorkspaceLayout>
    );
}
