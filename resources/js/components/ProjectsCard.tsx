import { Form } from '@inertiajs/react';

import Card from '@/components/Card';
import { when } from '@/components/when';
import type { Project } from '@/types/demo';
import { usePath } from '@/components/usePath';

export default function ProjectsCard({ projects }: { projects: Project[] }) {
    const path = usePath();
    return (
        <Card title="Projects" aside={<span className="text-xs text-muted">In this workspace's own database</span>}>
            <Form action={path('/projects')} method="post" resetOnSuccess className="flex gap-2">
                {({ errors, processing }) => (
                    <div className="flex w-full flex-col gap-1">
                        <div className="flex gap-2">
                            <label className="sr-only" htmlFor="project-name">
                                Project name
                            </label>
                            <input
                                id="project-name"
                                name="name"
                                required
                                maxLength={80}
                                placeholder="New project"
                                className="min-w-0 flex-1 rounded-md border border-line bg-white px-3 py-2 text-sm"
                            />
                            <button
                                type="submit"
                                disabled={processing}
                                className="rounded-md bg-teal px-4 py-2 text-sm font-semibold text-ink disabled:opacity-60"
                            >
                                New project
                            </button>
                        </div>
                        {errors.name && <p className="text-sm text-danger">{errors.name}</p>}
                    </div>
                )}
            </Form>
            {projects.length === 0 ? (
                <p className="mt-4 text-sm text-muted">No projects yet.</p>
            ) : (
                <ul className="mt-4 divide-y divide-line">
                    {projects.map((project) => (
                        <li key={project.id} className="flex justify-between gap-4 py-2 text-sm">
                            <span className="font-medium">{project.name}</span>
                            <span className="text-muted">{when(project.created_at)}</span>
                        </li>
                    ))}
                </ul>
            )}
        </Card>
    );
}
