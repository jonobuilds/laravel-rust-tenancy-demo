import { Head } from '@inertiajs/react';

import ProjectsCard from '@/components/ProjectsCard';
import WorkspaceLayout from '@/layouts/WorkspaceLayout';
import type { Project } from '@/types/demo';

export default function Projects({ projects }: { projects: Project[] }) {
    return (
        <WorkspaceLayout
            title="Projects"
            intro="A table in this workspace's own database. The other workspaces have a projects table too, with their own rows."
        >
            <Head title="Projects" />
            <ProjectsCard projects={projects} />
        </WorkspaceLayout>
    );
}
