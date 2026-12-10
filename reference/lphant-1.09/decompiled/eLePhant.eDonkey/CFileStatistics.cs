using System;

namespace eLePhant.eDonkey;

public class CFileStatistics
{
	private ushort[] m_UploadAvaibility;

	private uint m_SessionRequests;

	private ulong m_SessionUpload;

	private ulong m_SessionDownload;

	private ulong m_SessionDownloadWebCache;

	private DateTime m_StartTime;

	private DateTime m_TimeCompleted;

	private int m_QueuedClients;

	public ushort[] UploadAvaibility => m_UploadAvaibility;

	public uint SessionRequests => m_SessionRequests;

	public ulong SessionUpload => m_SessionUpload;

	public ulong SessionDownload => m_SessionDownload;

	public ulong SessionDownloadWebCache => m_SessionDownloadWebCache;

	public DateTime StartTime => m_StartTime;

	public DateTime TimeCompleted
	{
		get
		{
			return m_TimeCompleted;
		}
		set
		{
			m_TimeCompleted = value;
		}
	}

	public int QueuedClients => m_QueuedClients;

	public CFileStatistics()
	{
		m_StartTime = DateTime.Now;
		m_TimeCompleted = DateTime.MinValue;
	}

	public float GetAvgDown()
	{
		TimeSpan timeSpan = ((!(m_TimeCompleted == DateTime.MinValue)) ? (m_TimeCompleted - m_StartTime) : (DateTime.Now - m_StartTime));
		return (float)Math.Round((float)m_SessionDownload / 1024f / ((float)timeSpan.TotalSeconds + 1f), 1);
	}

	public float GetAvgUp()
	{
		TimeSpan timeSpan = ((!(m_TimeCompleted == DateTime.MinValue)) ? (m_TimeCompleted - m_StartTime) : (DateTime.Now - m_StartTime));
		return (float)Math.Round((float)m_SessionUpload / 1024f / ((float)timeSpan.TotalSeconds + 1f), 1);
	}

	public void ResetStartTime()
	{
		if (m_SessionDownload == 0)
		{
			m_StartTime = DateTime.Now;
		}
	}

	public void AddUploadChunksAvaibility(byte[] chunkStatus)
	{
		m_QueuedClients++;
		if (chunkStatus == null)
		{
			return;
		}
		if (m_UploadAvaibility == null)
		{
			m_UploadAvaibility = new ushort[chunkStatus.Length];
		}
		else if (chunkStatus.Length != m_UploadAvaibility.Length)
		{
			return;
		}
		for (int i = 0; i != chunkStatus.Length; i++)
		{
			if (chunkStatus[i] == 3)
			{
				ushort[] uploadAvaibility;
				ushort[] array = (uploadAvaibility = m_UploadAvaibility);
				int num = i;
				nint num2 = num;
				array[num] = (ushort)(uploadAvaibility[num2] + 1);
			}
		}
	}

	public void RemoveUploadChunksAvaibility(byte[] chunkStatus)
	{
		if (m_QueuedClients > 0)
		{
			m_QueuedClients--;
		}
		if (chunkStatus == null)
		{
			return;
		}
		if (m_UploadAvaibility == null)
		{
			m_UploadAvaibility = new ushort[chunkStatus.Length];
		}
		else if (chunkStatus.Length != m_UploadAvaibility.Length)
		{
			return;
		}
		for (int i = 0; i != chunkStatus.Length; i++)
		{
			if (chunkStatus[i] == 3 && m_UploadAvaibility[i] > 0)
			{
				ushort[] uploadAvaibility;
				ushort[] array = (uploadAvaibility = m_UploadAvaibility);
				int num = i;
				nint num2 = num;
				array[num] = (ushort)(uploadAvaibility[num2] - 1);
			}
		}
	}

	public void IncSessionRequests()
	{
		m_SessionRequests++;
	}

	public void IncSessionUpload(uint uploaded)
	{
		m_SessionUpload += uploaded;
	}

	public void IncSessionDownload(uint downloaded)
	{
		m_SessionDownload += downloaded;
	}

	public void IncSessionDownloadWebCache(uint downloaded)
	{
		m_SessionDownload += downloaded;
		m_SessionDownloadWebCache += downloaded;
	}
}
