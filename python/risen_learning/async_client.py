"""Awaitable clients. Each session has a single ordered worker for blocking SDK calls."""

import asyncio
from concurrent.futures import ThreadPoolExecutor
from functools import partial

from .client import Client, RisenLearningError
from .trail import Trail


class AsyncClient:
    """Use await AsyncClient.login() or await AsyncClient.resume().

    Dropping a wait cannot undo a write already running. Read the trail before retrying.
    """

    def __init__(self, client: Client, executor: ThreadPoolExecutor):
        self._client = client
        self._executor = executor
        self._closed = False

    @classmethod
    async def _open(cls, factory, *args, **kwargs):
        executor = ThreadPoolExecutor(max_workers=1, thread_name_prefix="risen-learning")
        try:
            client = await asyncio.get_running_loop().run_in_executor(executor, partial(factory, *args, **kwargs))
            return cls(client, executor)
        except BaseException:
            executor.shutdown(wait=False, cancel_futures=True)
            raise

    @classmethod
    async def login(cls, endpoint=None, **options) -> "AsyncClient":
        return await cls._open(Client.login, endpoint, **options)

    @classmethod
    async def resume(cls, endpoint=None, **options) -> "AsyncClient":
        return await cls._open(Client.resume, endpoint, **options)

    def _check(self):
        if self._closed:
            raise RisenLearningError("CLIENT_CLOSED", "this asynchronous client is closed")

    async def _call(self, method, *args, **kwargs):
        self._check()
        return await asyncio.get_running_loop().run_in_executor(self._executor, partial(method, *args, **kwargs))

    def trail(self, name: str) -> "AsyncTrail":
        self._check()
        return AsyncTrail(self, self._client.trail(name))

    async def write(self, content, session=None):
        return await self._call(self._client.write, content, session)

    async def read(self, session=None):
        return await self._call(self._client.read, session)

    async def logout(self) -> bool:
        self._check()
        self._closed = True
        try:
            return await asyncio.shield(asyncio.get_running_loop().run_in_executor(self._executor, self._client.logout))
        finally:
            self._executor.shutdown(wait=False)

    async def aclose(self):
        """Finish outstanding work without clearing the saved sign-in."""
        if not self._closed:
            self._closed = True
            self._executor.shutdown(wait=False)
        await asyncio.to_thread(self._executor.shutdown, wait=True)

    async def __aenter__(self):
        self._check()
        return self

    async def __aexit__(self, *exc):
        await self.aclose()


class AsyncTrail:
    """A local trail handle. The four gestures run on its client's worker."""

    def __init__(self, client: AsyncClient, trail: Trail):
        self._owner = client
        self._trail = trail
        self.name = trail.name

    async def write(self, outcome, confidence=None):
        return await self._owner._call(self._trail.write, outcome, confidence)

    async def read(self, hypothesis=None, omissions=None):
        return await self._owner._call(self._trail.read, hypothesis, omissions)

    async def deliberate(self, fingerprint=None, acts=None):
        return await self._owner._call(self._trail.deliberate, fingerprint, acts)

    async def decide(self, receipt=None, erratum=None, moment=None):
        return await self._owner._call(self._trail.decide, receipt, erratum, moment)

    async def forget(self):
        return await self._owner._call(self._trail.forget)
