import { Button, Input, Link } from '@fluxui-dev/react';
import { Form, Head } from '@inertiajs/react';

import AuthLayout from '@/layouts/AuthLayout';
import { usePath } from '@/components/usePath';

export default function Register() {
    const path = usePath();
    return (
        <AuthLayout
            title="Create an account"
            description="Enter your details below to create your account"
            footer={
                <>
                    Already have an account? <Link href={path('/login')}>Log in</Link>
                </>
            }
        >
            <Head title="Register" />

            <Form
                action={path('/register')}
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="flex flex-col gap-6"
            >
                <Input name="name" label="Name" placeholder="Full name" autoComplete="name" autoFocus required />

                <Input
                    name="email"
                    type="email"
                    label="Email address"
                    placeholder="email@example.com"
                    autoComplete="email"
                    required
                />

                <Input
                    name="password"
                    type="password"
                    label="Password"
                    placeholder="Password"
                    autoComplete="new-password"
                    viewable
                    required
                />

                <Input
                    name="password_confirmation"
                    type="password"
                    label="Confirm password"
                    placeholder="Confirm password"
                    autoComplete="new-password"
                    viewable
                    required
                />

                <Button type="submit" variant="primary" className="w-full">
                    Create account
                </Button>
            </Form>
        </AuthLayout>
    );
}
