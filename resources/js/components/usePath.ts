import { usePage } from '@inertiajs/react';

/**
 * A workspace path for this request: `/projects` on the workspace's subdomain, or
 * `/t/quiet-otter/projects` on the path fallback.
 */
export function usePath(): (path: string) => string {
    const base = usePage().props.workspace?.base ?? '';
    return (path: string) => base + path;
}
