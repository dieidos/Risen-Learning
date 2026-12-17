//! One worker owns the session. The caller can use any Rust executor.
use crate::{err, trail::Advice, Ask, Client, Error, Moment, School, TrailReading};
use async_channel::{bounded, Sender};
use serde_json::Value;

type Job = Box<dyn FnOnce(&Client) + Send>;

/// Awaitable client. Dropping the last handle lets the worker finish and exit.
/// Cancelling a wait does not roll back an operation already sent to the engine.
pub struct AsyncClient {
    jobs: Sender<Job>,
    session: String,
}

fn stopped() -> Error {
    err(
        "OUTCOME_UNKNOWN",
        "worker stopped. Read the trail before retrying",
    )
}

impl AsyncClient {
    async fn start(
        open: impl FnOnce() -> Result<Client, Error> + Send + 'static,
    ) -> Result<Self, Error> {
        let (jobs, queue) = bounded::<Job>(64);
        let (ready, opened) = bounded(1);
        std::thread::Builder::new()
            .name("risen-learning".into())
            .spawn(move || {
                let client = match open() {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = ready.send_blocking(Err(e));
                        return;
                    }
                };
                if ready
                    .send_blocking(Ok(client.session_id().to_owned()))
                    .is_err()
                {
                    return;
                }
                while let Ok(job) = queue.recv_blocking() {
                    job(&client);
                }
            })
            .map_err(|e| err("WORKER_UNAVAILABLE", e.to_string()))?;
        let session = opened.recv().await.map_err(|_| stopped())??;
        Ok(Self { jobs, session })
    }

    pub async fn login(endpoint: Option<&str>, device: Option<bool>) -> Result<Self, Error> {
        let url = endpoint.map(str::to_owned);
        Self::start(move || Client::login(url.as_deref(), device)).await
    }

    pub async fn resume(endpoint: Option<&str>) -> Result<Self, Error> {
        let url = endpoint.map(str::to_owned);
        Self::start(move || Client::resume(url.as_deref(), None)).await
    }

    pub fn session_id(&self) -> &str {
        &self.session
    }

    async fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Client) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let (answer, response) = bounded(1);
        self.jobs
            .send(Box::new(move |client| {
                if !answer.is_closed() {
                    let _ = answer.send_blocking(f(client));
                }
            }))
            .await
            .map_err(|_| stopped())?;
        response.recv().await.map_err(|_| stopped())?
    }

    pub fn trail<'a>(&'a self, name: &str) -> Result<AsyncTrail<'a>, Error> {
        if name.is_empty() {
            return Err(err(
                "INVALID_REQUEST",
                "a trail is named by a non-empty text",
            ));
        }
        Ok(AsyncTrail {
            client: self,
            name: name.to_owned(),
        })
    }

    pub async fn write(&self, content: Value, session: Option<&str>) -> Result<Value, Error> {
        let s = session.map(str::to_owned);
        self.call(move |c| c.write(content, s.as_deref())).await
    }
    pub async fn read(&self, session: Option<&str>) -> Result<Value, Error> {
        let s = session.map(str::to_owned);
        self.call(move |c| c.read(s.as_deref())).await
    }
    pub async fn logout(self) -> Result<bool, Error> {
        self.call(Client::logout).await
    }
}

/// A named trail sharing the session and queue of its client.
pub struct AsyncTrail<'a> {
    client: &'a AsyncClient,
    name: String,
}

impl AsyncTrail<'_> {
    async fn call<T: Send + 'static>(
        &self,
        f: impl FnOnce(crate::Trail<'_>) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let name = self.name.clone();
        self.client.call(move |c| f(c.trail(&name)?)).await
    }
    pub async fn write(&self, outcome: i8, confidence: Option<f32>) -> Result<Value, Error> {
        self.call(move |t| t.write(outcome, confidence)).await
    }
    pub async fn read(&self) -> Result<TrailReading, Error> {
        self.call(|t| t.read()).await
    }
    pub async fn read_supposing(
        &self,
        hypothesis: &[i8],
        omissions: &[usize],
    ) -> Result<Value, Error> {
        let (h, o) = (hypothesis.to_vec(), omissions.to_vec());
        self.call(move |t| t.read_supposing(&h, &o)).await
    }
    pub async fn deliberate(&self, fingerprint: &str, acts: Option<u64>) -> Result<String, Error> {
        let key = fingerprint.to_owned();
        self.call(move |t| t.deliberate(&key, acts)).await
    }
    pub async fn write_school(&self, school: &School) -> Result<Value, Error> {
        let s = school.clone();
        self.call(move |t| t.write_school(&s)).await
    }
    pub async fn write_day(&self, moments: &[Moment]) -> Result<Value, Error> {
        let m = moments.to_vec();
        self.call(move |t| t.write_day(&m)).await
    }
    pub async fn deliberate_moments(&self, acts: &[Ask]) -> Result<Advice, Error> {
        let a = acts.to_vec();
        self.call(move |t| t.deliberate_moments(&a)).await
    }
    pub async fn decide_moment(&self, moment: &Ask) -> Result<Advice, Error> {
        let m = moment.clone();
        self.call(move |t| t.decide_moment(&m)).await
    }
    pub async fn decide(&self) -> Result<Value, Error> {
        self.call(|t| t.decide()).await
    }
    pub async fn decide_receipt(&self, receipt: &Value) -> Result<Value, Error> {
        let r = receipt.clone();
        self.call(move |t| t.decide_receipt(&r)).await
    }
    pub async fn decide_erratum(&self, rank: u64, outcome: i8) -> Result<Value, Error> {
        self.call(move |t| t.decide_erratum(rank, outcome)).await
    }
    pub async fn forget(&self) -> Result<u64, Error> {
        self.call(|t| t.forget()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::Future,
        sync::Arc,
        task::{Context, Poll, Wake, Waker},
        thread,
        time::Duration,
    };

    struct Notify(thread::Thread);
    impl Wake for Notify {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    fn wait<T>(f: impl Future<Output = T>) -> T {
        let waker = Waker::from(Arc::new(Notify(thread::current())));
        let mut cx = Context::from_waker(&waker);
        let mut f = std::pin::pin!(f);
        loop {
            if let Poll::Ready(value) = f.as_mut().poll(&mut cx) {
                return value;
            }
            thread::park_timeout(Duration::from_secs(2));
        }
    }

    #[test]
    fn session_runs_off_thread_and_keeps_errors() {
        let caller = thread::current().id();
        let client = wait(AsyncClient::start(move || {
            assert_ne!(thread::current().id(), caller);
            Ok(Client::new(None, None).session("async-test"))
        }))
        .unwrap();
        assert_eq!(client.session_id(), "async-test");
        assert!(client.trail("").is_err());
        let trail = client.trail("demo").unwrap();
        assert_eq!(
            wait(trail.write(2, None)).unwrap_err().code,
            "INVALID_REQUEST"
        );
        assert_ne!(
            wait(client.call(|_| Ok(thread::current().id()))).unwrap(),
            caller
        );
    }

    #[test]
    fn dropping_a_wait_does_not_overtake_a_started_call() {
        let client = wait(AsyncClient::start(|| Ok(Client::new(None, None)))).unwrap();
        let (entered, started) = std::sync::mpsc::channel();
        let (release, gate) = std::sync::mpsc::channel();
        let (done, check) = std::sync::mpsc::channel();
        let mut first = Box::pin(client.call(move |_| {
            entered.send(()).unwrap();
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
            done.send(1).unwrap();
            Ok(())
        }));
        let waker = Waker::from(Arc::new(Notify(thread::current())));
        let mut cx = Context::from_waker(&waker);
        assert!(first.as_mut().poll(&mut cx).is_pending());
        started.recv_timeout(Duration::from_secs(5)).unwrap();
        drop(first);
        let mut second = Box::pin(client.call(move |_| Ok(check.try_recv().unwrap())));
        assert!(second.as_mut().poll(&mut cx).is_pending());
        release.send(()).unwrap();
        assert_eq!(wait(second).unwrap(), 1);
    }
}
