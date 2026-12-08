import { Head } from '@inertiajs/react';

import JobsCacheCard from '@/components/JobsCacheCard';
import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import type { CacheDemo, JobResult } from '@/types/demo';

export default function Jobs({ jobs }: { jobs: { results: JobResult[]; waiting: number; cache: CacheDemo } }) {
    return (
        <WorkspaceLayout
            title="Jobs and cache"
            intro="Queued jobs carry their workspace with them, and the cache keeps each workspace's entries apart under the same keys."
        >
            <Head title="Jobs and cache" />
            <JobsCacheCard results={jobs.results} waiting={jobs.waiting} cache={jobs.cache} />
        </WorkspaceLayout>
    );
}
