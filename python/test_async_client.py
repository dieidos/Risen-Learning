import no_real_keychain  # noqa: F401
import asyncio
import threading
from types import SimpleNamespace

import pytest

from risen_learning import AsyncClient, Client, RisenLearningError


def test_order_and_cancellation(monkeypatch):
    running = threading.Event()
    release = threading.Event()
    main = threading.get_ident()
    calls = []

    class LocalTrail:
        name = "test"

        def write(self, outcome, confidence):
            assert threading.get_ident() != main
            running.set()
            assert release.wait(5)
            calls.append(outcome)

        def read(self, hypothesis, omissions):
            return list(calls)

    def login(*args, **kwargs):
        assert threading.get_ident() != main
        return SimpleNamespace(trail=lambda name: LocalTrail())

    monkeypatch.setattr(Client, "login", staticmethod(login))

    async def run():
        async with await AsyncClient.login() as client:
            trail = client.trail("test")
            task = asyncio.create_task(trail.write(1))
            try:
                assert await asyncio.to_thread(running.wait, 3)
                task.cancel()
                with pytest.raises(asyncio.CancelledError):
                    await task
                read = asyncio.create_task(trail.read())
                await asyncio.sleep(0)
                assert not read.done()
            finally:
                release.set()
            assert await read == [1]
        with pytest.raises(RisenLearningError) as error:
            await trail.read()
        assert error.value.code == "CLIENT_CLOSED"
        await client.aclose()

    asyncio.run(run())


def test_resume_logout_and_refusals(monkeypatch):
    def refused():
        raise RisenLearningError("TOO_FAST", "wait", 7)

    monkeypatch.setattr(Client, "resume", staticmethod(lambda *a, **k: SimpleNamespace(logout=refused)))

    async def run():
        client = await AsyncClient.resume()
        with pytest.raises(RisenLearningError) as error:
            await client.logout()
        assert error.value.code == "TOO_FAST"
        with pytest.raises(RisenLearningError) as error:
            client.trail("test")
        assert error.value.code == "CLIENT_CLOSED"

    asyncio.run(run())
