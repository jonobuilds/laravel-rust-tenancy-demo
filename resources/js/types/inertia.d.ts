import '@inertiajs/core';

export interface User {
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    created_at: string;
    updated_at: string;
}

/** The workspace the request was resolved to, on tenant pages. */
export interface Workspace {
    key: string;
    name: string;
    host: string;
    url: string;
    base: string;
    showcase: boolean;
    accent: string | null;
    deletes_at: string | null;
}

/** "How this request was resolved": every value read from the live request. */
export interface Resolved {
    tenant: string;
    identified_by: string;
    database: string;
    database_user: string;
    session_cookie: string;
    cache_store: string;
    queue_tag: string;
    trace_span: string;
}

export interface OtherShowcase {
    key: string;
    name: string;
    url: string;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            auth: { user: User | null };
            status: string | null;
            central_url: string;
            repository_url: string;
            package_version: string;
            workspace: Workspace | null;
            resolved: Resolved | null;
            other_showcase: OtherShowcase | null;
        };
    }
}
