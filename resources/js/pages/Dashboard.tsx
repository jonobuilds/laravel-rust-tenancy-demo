import { Head } from '@inertiajs/react';

import JobsCacheCard from '@/components/JobsCacheCard';
import LifeCard from '@/components/LifeCard';
import ProjectsCard from '@/components/ProjectsCard';
import SettingsCard from '@/components/SettingsCard';
import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import type { CacheDemo, JobResult, Life, Project, WorkspaceSettings } from '@/types/demo';

interface Props {
    projects: Project[];
    jobs: { results: JobResult[]; waiting: number; cache: CacheDemo };
    settings: WorkspaceSettings;
    life: Life;
}

export default function Dashboard({ projects, jobs, settings, life }: Props) {
    return (
        <WorkspaceLayout
            title="Overview"
            intro="Everything on this page came from this workspace's own database, on its own login role."
        >
            <Head title="Overview" />
            <ProjectsCard projects={projects} />
            <JobsCacheCard results={jobs.results} waiting={jobs.waiting} cache={jobs.cache} />
            <div className="grid gap-8 xl:grid-cols-2">
                <SettingsCard settings={settings} />
                <LifeCard life={life} />
            </div>
        </WorkspaceLayout>
    );
}
