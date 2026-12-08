export interface Project {
    id: number;
    name: string;
    created_at: string;
}

export interface JobResult {
    id: number;
    message: string;
    ran_as_database: string;
    ran_as_user: string;
    queued_at: string;
    created_at: string;
}

export interface CacheDemo {
    key: string;
    value: string | null;
}

export interface WorkspaceSettings {
    accent: string;
    primary_domain: string;
}

export interface LifeEvent {
    event: string;
    detail: string;
    created_at: string;
}

export interface Life {
    created_at: string | null;
    deletes_at: string | null;
    events: LifeEvent[];
}
