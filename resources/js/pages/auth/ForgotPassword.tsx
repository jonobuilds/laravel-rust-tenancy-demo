import { Button, Callout, Input, Link } from '@fluxui-dev/react';
import { Form, Head, usePage } from '@inertiajs/react';

import AuthLayout from '@/layouts/AuthLayout';
import { usePath } from '@/components/usePath';

export default function ForgotPassword() {
    const path = usePath();
    const { status } = usePage().props;

    return (
        <AuthLayout
            title="Forgot password"
            description="Enter your email to receive a password reset link"
            footer={
                <>
                    Or, return to <Link href={path('/login')}>log in</Link>
                </>
            }
        >
            <Head title="Forgot password" />

            {status && <Callout variant="success" heading={status} className="mb-6" />}

            <Form action={path('/forgot-password')} method="post" className="flex flex-col gap-6">
                <Input
                    name="email"
                    type="email"
                    label="Email address"
                    placeholder="email@example.com"
                    autoComplete="email"
                    autoFocus
                    required
                />

                <Button type="submit" variant="primary" className="w-full">
                    Email password reset link
                </Button>
            </Form>
        </AuthLayout>
    );
}
