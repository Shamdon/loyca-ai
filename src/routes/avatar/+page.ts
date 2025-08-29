import type { PageLoad } from './$types';

export const load: PageLoad = async () => {
	return {
		title: 'Avatar'
	};
};

export const prerender = false;
export const ssr = false;
